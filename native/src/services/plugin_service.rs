//! Install/list/enable plugin packs.
//!
//! Packs contain `<data_dir>/plugins/<id>/plugin.json`, an optional declared
//! `middleware.js`, and a tiny `install.json` recording the source. Folder
//! installs validate and copy scripts; URL installs accept JSON manifests only.
//! Enabled ids live in the settings blob.

use crate::error::AppError;
use crate::models::plugin::{
    self, PluginDetail, PluginManifest, PluginPreset, PluginSummary, MANIFEST_MAX_BYTES,
};
use crate::models::settings::AppSettings;
use crate::paths::AppPaths;
use crate::services::http_client::{build_outbound_http_client_with_timeouts, OutboundTimeouts};
use crate::services::settings_service::SettingsService;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Serializes load-modify-save of `plugins_enabled_json`. A `tokio` mutex keeps
/// the future `Send`, which matters because command dispatch runs on the runtime.
static SETTINGS_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const PLUGIN_FILE: &str = "plugin.json";
const INSTALL_FILE: &str = "install.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct InstallInfo {
    source: String,
}

impl Default for InstallInfo {
    fn default() -> Self {
        Self {
            source: "local".to_string(),
        }
    }
}

fn validation(code: &'static str, message: String) -> AppError {
    AppError::Validation {
        code,
        message,
        details: None,
        recoverable: true,
    }
}

fn filesystem(code: &'static str, message: String) -> AppError {
    AppError::Filesystem {
        code,
        message,
        details: None,
        recoverable: true,
    }
}

fn pack_dir(paths: &AppPaths, id: &str) -> Result<PathBuf, AppError> {
    plugin::validate_pack_id(id)?;
    Ok(paths.plugins_dir.join(id))
}

async fn read_install_info(dir: &Path) -> InstallInfo {
    let path = dir.join(INSTALL_FILE);
    match tokio::fs::read_to_string(&path).await {
        Ok(contents) => serde_json::from_str(&contents).unwrap_or_default(),
        Err(_) => InstallInfo::default(),
    }
}

async fn read_pack(paths: &AppPaths, id: &str) -> Result<(PluginManifest, InstallInfo), AppError> {
    let dir = pack_dir(paths, id)?;
    if !dir.is_dir() {
        return Err(filesystem(
            "plugin.not_installed",
            format!("插件 {id} 未安装。"),
        ));
    }
    let bytes = tokio::fs::read(dir.join(PLUGIN_FILE))
        .await
        .map_err(|error| {
            filesystem("plugin.read_failed", format!("读取插件 {id} 失败：{error}"))
        })?;
    let manifest = plugin::parse_manifest(&bytes)?;
    Ok((manifest, read_install_info(&dir).await))
}

fn enabled_ids(settings: &AppSettings) -> BTreeSet<String> {
    settings
        .plugins_enabled_json
        .as_deref()
        .and_then(|value| serde_json::from_str::<Vec<String>>(value).ok())
        .map(|values| values.into_iter().collect())
        .unwrap_or_default()
}

async fn mutate_enabled<F>(paths: &AppPaths, mutate: F) -> Result<(), AppError>
where
    F: FnOnce(&mut BTreeSet<String>),
{
    let _guard = SETTINGS_LOCK.lock().await;
    let mut settings = SettingsService::load(paths).await?;
    let mut ids = enabled_ids(&settings);
    mutate(&mut ids);
    settings.plugins_enabled_json = Some(
        serde_json::to_string(&ids.into_iter().collect::<Vec<_>>())
            .map_err(|error| validation("plugin.settings_serialize_failed", error.to_string()))?,
    );
    SettingsService::save(paths, &settings).await
}

async fn install_bytes(
    paths: &AppPaths,
    bytes: &[u8],
    source: &str,
    middleware_js: Option<&[u8]>,
) -> Result<PluginSummary, AppError> {
    let manifest = plugin::parse_manifest(bytes)?;
    if let Some(js) = middleware_js {
        crate::services::plugin_middleware::PluginMiddleware::validate_package(&manifest, js)?;
    }
    let _effects = crate::services::plugin_actions::LIFECYCLE.write().await;
    tokio::fs::create_dir_all(&paths.plugins_dir)
        .await
        .map_err(|e| filesystem("plugin.dir_create_failed", e.to_string()))?;
    let root = tokio::fs::canonicalize(&paths.plugins_dir)
        .await
        .map_err(|e| filesystem("plugin.dir_resolve", e.to_string()))?;
    let target = root.join(&manifest.id);
    if target.parent() != Some(root.as_path()) {
        return Err(validation("plugin.path_invalid", "插件路径越界".into()));
    }
    // New version is prepared completely outside the live package directory.
    let staging = tempfile::Builder::new()
        .prefix("__install-")
        .tempdir_in(&root)
        .map_err(|e| filesystem("plugin.staging", e.to_string()))?;
    let staged = staging.path().join("next");
    let backup = staging.path().join("previous");
    tokio::fs::create_dir(&staged)
        .await
        .map_err(|e| filesystem("plugin.staging", e.to_string()))?;
    tokio::fs::write(staged.join(PLUGIN_FILE), bytes)
        .await
        .map_err(|e| filesystem("plugin.write_failed", e.to_string()))?;
    if let Some(js) = middleware_js {
        tokio::fs::write(staged.join("middleware.js"), js)
            .await
            .map_err(|e| filesystem("plugin.write_failed", e.to_string()))?;
    }
    let info = InstallInfo {
        source: source.into(),
    };
    tokio::fs::write(
        staged.join(INSTALL_FILE),
        serde_json::to_vec(&info)
            .map_err(|e| validation("plugin.install_info_failed", e.to_string()))?,
    )
    .await
    .map_err(|e| filesystem("plugin.write_failed", e.to_string()))?;
    // Settings are prepared before the live directory is touched; publication
    // happens under the same lock used by loader snapshots, without an await.
    let _settings = SETTINGS_LOCK.lock().await;
    let mut settings = SettingsService::load(paths).await?;
    let mut ids = enabled_ids(&settings);
    ids.insert(manifest.id.clone());
    settings.plugins_enabled_json = Some(
        serde_json::to_string(&ids.into_iter().collect::<Vec<_>>())
            .map_err(|e| validation("plugin.settings_serialize_failed", e.to_string()))?,
    );
    let contents = serde_json::to_vec_pretty(&settings)
        .map_err(|e| validation("plugin.settings_serialize_failed", e.to_string()))?;
    let mut staged_settings = tempfile::NamedTempFile::new_in(
        paths
            .settings_file
            .parent()
            .ok_or_else(|| validation("plugin.settings_path", "设置路径无效".into()))?,
    )
    .map_err(|e| filesystem("plugin.settings_stage", e.to_string()))?;
    std::io::Write::write_all(&mut staged_settings, &contents)
        .map_err(|e| filesystem("plugin.settings_stage", e.to_string()))?;
    let publish =
        crate::services::plugin_middleware::with_package_lock(|| -> Result<(), AppError> {
            let had_previous = target.exists();
            if had_previous {
                std::fs::rename(&target, &backup)
                    .map_err(|e| filesystem("plugin.replace_failed", e.to_string()))?;
            }
            if let Err(error) = std::fs::rename(&staged, &target) {
                if had_previous {
                    std::fs::rename(&backup, &target).map_err(|restore| {
                        filesystem("plugin.rollback_failed", format!("{error}; {restore}"))
                    })?;
                }
                return Err(filesystem("plugin.replace_failed", error.to_string()));
            }
            if let Err(error) = staged_settings.persist(&paths.settings_file) {
                std::fs::rename(&target, &staged).map_err(|restore| {
                    filesystem("plugin.rollback_failed", format!("{error}; {restore}"))
                })?;
                if had_previous {
                    std::fs::rename(&backup, &target).map_err(|restore| {
                        filesystem("plugin.rollback_failed", format!("{error}; {restore}"))
                    })?;
                }
                return Err(filesystem("plugin.settings_publish", error.to_string()));
            }
            Ok(())
        });
    if let Err(error) = publish {
        // Never let TempDir cleanup erase the only surviving previous version.
        if backup.exists() {
            let retained = staging.keep();
            crate::services::plugin_host::log(
                &manifest.id,
                "error",
                &format!("Rollback backup retained at {}", retained.display()),
            );
        }
        crate::services::plugin_middleware::mark_dirty();
        return Err(error);
    }
    crate::services::plugin_middleware::mark_dirty();
    Ok(manifest.summary(true, source))
}

pub struct PluginService;

impl PluginService {
    pub async fn list(paths: &AppPaths) -> Result<Vec<PluginSummary>, AppError> {
        let settings = SettingsService::load(paths).await?;
        let enabled = enabled_ids(&settings);
        tokio::fs::create_dir_all(&paths.plugins_dir)
            .await
            .map_err(|error| filesystem("plugin.dir_create_failed", error.to_string()))?;
        let mut entries = tokio::fs::read_dir(&paths.plugins_dir)
            .await
            .map_err(|error| filesystem("plugin.read_failed", error.to_string()))?;
        let mut summaries = Vec::new();
        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(|error| filesystem("plugin.read_failed", error.to_string()))?
        {
            if !entry.path().is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().to_string();
            // A malformed or unsupported pack is skipped, never fatal: one bad
            // directory cannot make the whole settings page unusable.
            let (manifest, install_info) = match read_pack(paths, &id).await {
                Ok(pack) => pack,
                Err(_) => continue,
            };
            summaries.push(manifest.summary(enabled.contains(&id), &install_info.source));
        }
        summaries.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(summaries)
    }

    pub async fn get_detail(paths: &AppPaths, id: &str) -> Result<PluginDetail, AppError> {
        let (manifest, install_info) = read_pack(paths, id).await?;
        let settings = SettingsService::load(paths).await?;
        Ok(PluginDetail {
            manifest,
            enabled: enabled_ids(&settings).contains(id),
            source: install_info.source,
            path: pack_dir(paths, id)?.display().to_string(),
        })
    }

    /// Install `plugin.json` and its optional declared `middleware.js` from a directory.
    pub async fn install_folder(paths: &AppPaths, folder: &str) -> Result<PluginSummary, AppError> {
        if folder.trim().is_empty() {
            return Err(validation(
                "plugin.install_path_required",
                "请选择插件目录。".into(),
            ));
        }
        let source_path = PathBuf::from(folder);
        let canonical = tokio::fs::canonicalize(&source_path)
            .await
            .map_err(|error| {
                filesystem(
                    "plugin.source_not_found",
                    format!("找不到插件目录：{error}"),
                )
            })?;
        let manifest_path = canonical.join(PLUGIN_FILE);
        let bytes = tokio::fs::read(&manifest_path).await.map_err(|error| {
            filesystem(
                "plugin.manifest_not_found",
                format!("目录中找不到 {PLUGIN_FILE}：{error}"),
            )
        })?;
        let manifest = plugin::parse_manifest(&bytes)?;
        let middleware_js = match &manifest.contributes.middleware {
            Some(contribution) => Some(
                tokio::fs::read(canonical.join(&contribution.file))
                    .await
                    .map_err(|error| {
                        filesystem(
                            "plugin.script_not_found",
                            format!("找不到中间件脚本：{error}"),
                        )
                    })?,
            ),
            None => None,
        };
        install_bytes(paths, &bytes, "local", middleware_js.as_deref()).await
    }

    /// Install a JSON manifest from a URL. An optional SHA-256 digest is
    /// advisory: invalid values or mismatches return warnings, not failures.
    pub async fn install_url(
        paths: &AppPaths,
        url: &str,
        sha256: &str,
    ) -> Result<PluginSummary, AppError> {
        let parsed = url::Url::parse(url).map_err(|_| {
            validation(
                "plugin.install_url_invalid",
                "插件地址不是合法的 URL。".into(),
            )
        })?;
        if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
            return Err(validation(
                "plugin.install_url_invalid",
                "插件地址仅支持 http/https。".into(),
            ));
        }
        let digest = sha256.trim().to_ascii_lowercase();

        let client = build_outbound_http_client_with_timeouts(OutboundTimeouts {
            total: Some(Duration::from_secs(30)),
            connect: Some(Duration::from_secs(10)),
            read: Some(Duration::from_secs(15)),
        })
        .map_err(|error| validation("plugin.http_client_failed", error))?;
        let mut response = client
            .get(parsed.clone())
            .send()
            .await
            .map_err(|error| validation("plugin.download_failed", error.to_string()))?;
        if !response.status().is_success() {
            return Err(validation(
                "plugin.download_failed",
                format!("下载插件失败：HTTP {}", response.status()),
            ));
        }

        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| validation("plugin.download_failed", error.to_string()))?
        {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > MANIFEST_MAX_BYTES {
                return Err(validation(
                    "plugin.manifest_too_large",
                    format!("插件清单超过 {MANIFEST_MAX_BYTES} 字节上限。"),
                ));
            }
        }

        // A caller-provided digest is useful feedback, not an installation gate.
        // Compare in memory so concurrent installs never share a temporary file.
        let mut warnings = Vec::new();
        if !digest.is_empty() {
            if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                warnings.push("SHA-256 校验值格式无效，已跳过校验并继续安装。".into());
            } else if format!("{:x}", Sha256::digest(&bytes)) != digest {
                warnings.push(
                    "SHA-256 校验值与下载内容不匹配，已继续安装；请确认插件来源可信。".into(),
                );
            }
        }
        let manifest = plugin::parse_manifest(&bytes)?;
        if manifest.contributes.middleware.is_some() {
            return Err(validation(
                "plugin.middleware_url_unsupported",
                "含中间件脚本的插件请用本地文件夹安装。".into(),
            ));
        }
        let mut summary = install_bytes(paths, &bytes, "url", None).await?;
        summary.warnings.extend(warnings);
        Ok(summary)
    }

    pub async fn uninstall(paths: &AppPaths, id: &str) -> Result<(), AppError> {
        let _effects = crate::services::plugin_actions::LIFECYCLE.write().await;
        let dir = pack_dir(paths, id)?;
        if !dir.is_dir() {
            return Err(filesystem(
                "plugin.not_installed",
                format!("插件 {id} 未安装。"),
            ));
        }
        tokio::fs::remove_dir_all(&dir)
            .await
            .map_err(|error| filesystem("plugin.uninstall_failed", error.to_string()))?;
        let result = mutate_enabled(paths, |ids| {
            ids.remove(id);
        })
        .await;
        crate::services::plugin_middleware::mark_dirty();
        result
    }

    pub async fn set_enabled(paths: &AppPaths, id: &str, enabled: bool) -> Result<(), AppError> {
        let _effects = crate::services::plugin_actions::LIFECYCLE.write().await;
        // Validate the id and confirm the pack exists before touching settings.
        let _ = read_pack(paths, id).await?;
        mutate_enabled(paths, |ids| {
            if enabled {
                ids.insert(id.to_string());
            } else {
                ids.remove(id);
            }
        })
        .await?;
        crate::services::plugin_middleware::mark_dirty();
        Ok(())
    }

    /// Presets from enabled packs only. Disabled or unreadable packs contribute
    /// nothing, so disabling a pack takes effect on the very next query.
    pub async fn list_enabled_presets(paths: &AppPaths) -> Result<Vec<PluginPreset>, AppError> {
        let settings = SettingsService::load(paths).await?;
        let enabled = enabled_ids(&settings);
        let mut presets = Vec::new();
        for id in enabled {
            if let Ok((manifest, _)) = read_pack(paths, &id).await {
                presets.extend(manifest.namespaced_presets());
            }
        }
        presets.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(presets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::platform::PlatformId;
    use tempfile::tempdir;

    fn manifest_json(id: &str) -> String {
        format!(
            r#"{{
                "schema_version": 1,
                "id": "{id}",
                "version": "1.0.0",
                "name": "Test Pack",
                "description": "fixture",
                "author": "tester",
                "license": "MIT",
                "contributes": {{
                    "provider_presets": [{{
                        "id": "primary",
                        "platform": "codex",
                        "label": "Test Relay",
                        "provider": "Test",
                        "default_name": "Test Relay",
                        "base_url": "https://relay.test/v1",
                        "interface_format": "openai",
                        "model_mappings": [{{"from": "m1", "to": "m1"}}]
                    }}]
                }}
            }}"#
        )
    }

    async fn pack_fixture(id: &str) -> (tempfile::TempDir, AppPaths) {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_data_dir(dir.path().to_path_buf());
        paths.ensure().await.unwrap();
        let folder = dir.path().join("source");
        tokio::fs::create_dir_all(&folder).await.unwrap();
        tokio::fs::write(folder.join(PLUGIN_FILE), manifest_json(id))
            .await
            .unwrap();
        (dir, paths)
    }

    #[tokio::test]
    async fn review_failed_update_preserves_installed_bytes_and_settings() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        let (_dir, paths) = pack_fixture("atomic-pack").await;
        let source = paths.data_dir.join("source");
        let original = manifest_json("atomic-pack").replace(
            "\"contributes\": {",
            "\"contributes\": {\"middleware\": {\"file\": \"middleware.js\"},",
        );
        tokio::fs::write(source.join(PLUGIN_FILE), &original)
            .await
            .unwrap();
        tokio::fs::write(
            source.join("middleware.js"),
            "function onRequest(b){return b;}",
        )
        .await
        .unwrap();
        PluginService::install_folder(&paths, source.to_str().unwrap())
            .await
            .unwrap();
        let settings = tokio::fs::read(&paths.settings_file).await.unwrap();
        tokio::fs::write(source.join(PLUGIN_FILE), original.replace("1.0.0", "2.0.0"))
            .await
            .unwrap();
        for broken in ["x".repeat(256 * 1024 + 1), "function onRequest( {".into()] {
            tokio::fs::write(source.join("middleware.js"), broken)
                .await
                .unwrap();
            assert!(
                PluginService::install_folder(&paths, source.to_str().unwrap())
                    .await
                    .is_err()
            );
            assert_eq!(
                tokio::fs::read_to_string(paths.plugins_dir.join("atomic-pack/plugin.json"))
                    .await
                    .unwrap(),
                original
            );
            assert_eq!(
                tokio::fs::read(&paths.settings_file).await.unwrap(),
                settings
            );
        }
    }

    #[tokio::test]
    async fn review_uninstall_invalidates_runtime_even_when_settings_fail() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        let (_dir, paths) = pack_fixture("uninstall-watch").await;
        let source = paths.data_dir.join("source");
        let manifest = manifest_json("uninstall-watch").replace(
            "\"contributes\": {",
            "\"contributes\": {\"middleware\": {\"file\": \"middleware.js\"},",
        );
        tokio::fs::write(source.join(PLUGIN_FILE), manifest)
            .await
            .unwrap();
        tokio::fs::write(
            source.join("middleware.js"),
            "function onRequest(b){return b;}",
        )
        .await
        .unwrap();
        PluginService::install_folder(&paths, source.to_str().unwrap())
            .await
            .unwrap();
        crate::services::plugin_middleware::PluginMiddleware::configure(&paths).unwrap();
        assert!(crate::services::plugin_contract::descriptor("pack:uninstall-watch").is_some());
        tokio::fs::write(&paths.settings_file, "not json")
            .await
            .unwrap();
        assert!(PluginService::uninstall(&paths, "uninstall-watch")
            .await
            .is_err());
        assert!(crate::services::plugin_contract::descriptor("pack:uninstall-watch").is_none());
    }

    #[tokio::test]
    async fn folder_install_copies_middleware_script() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        let (_dir, paths) = pack_fixture("mw-pack").await;
        let source = paths.data_dir.join("source");
        let json = manifest_json("mw-pack").replace(
            "\"contributes\": {",
            "\"contributes\": {\"middleware\": {\"file\": \"middleware.js\"},",
        );
        tokio::fs::write(source.join(PLUGIN_FILE), json)
            .await
            .unwrap();
        tokio::fs::write(
            source.join("middleware.js"),
            "function onRequest(body) { return body; }",
        )
        .await
        .unwrap();

        PluginService::install_folder(&paths, source.to_str().unwrap())
            .await
            .unwrap();

        assert!(paths
            .plugins_dir
            .join("mw-pack")
            .join("middleware.js")
            .is_file());
    }

    #[tokio::test]
    async fn install_list_disable_and_uninstall_round_trip() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        let (_dir, paths) = pack_fixture("test-pack").await;
        let source = paths.data_dir.join("source");

        let summary = PluginService::install_folder(&paths, source.to_str().unwrap())
            .await
            .unwrap();
        assert_eq!(summary.id, "test-pack");
        assert!(summary.enabled);
        assert_eq!(summary.source, "local");
        assert_eq!(summary.preset_count, 1);

        let list = PluginService::list(&paths).await.unwrap();
        assert_eq!(list.len(), 1);
        assert!(list[0].enabled);

        let detail = PluginService::get_detail(&paths, "test-pack")
            .await
            .unwrap();
        assert_eq!(detail.manifest.name, "Test Pack");
        assert_eq!(
            std::path::Path::new(&detail.path).file_name(),
            Some(std::ffi::OsStr::new("test-pack"))
        );

        let presets = PluginService::list_enabled_presets(&paths).await.unwrap();
        assert_eq!(presets.len(), 1);
        assert_eq!(presets[0].id, "test-pack:primary");

        PluginService::set_enabled(&paths, "test-pack", false)
            .await
            .unwrap();
        assert!(PluginService::list_enabled_presets(&paths)
            .await
            .unwrap()
            .is_empty());
        assert!(!PluginService::list(&paths).await.unwrap()[0].enabled);

        PluginService::uninstall(&paths, "test-pack").await.unwrap();
        assert!(PluginService::list(&paths).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn rejects_pack_id_path_traversal() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        let (_dir, paths) = pack_fixture("safe-pack").await;
        let error = PluginService::set_enabled(&paths, "../escape", true)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "plugin.id_invalid");
    }

    #[tokio::test]
    async fn skips_broken_packs_without_failing_the_list() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        let (_dir, paths) = pack_fixture("safe-pack").await;
        let source = paths.data_dir.join("source");
        PluginService::install_folder(&paths, source.to_str().unwrap())
            .await
            .unwrap();
        let broken = paths.plugins_dir.join("broken");
        tokio::fs::create_dir_all(&broken).await.unwrap();
        tokio::fs::write(broken.join(PLUGIN_FILE), b"not json")
            .await
            .unwrap();
        let list = PluginService::list(&paths).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "safe-pack");
    }

    #[test]
    fn platform_parse_is_reused_for_preset_validation() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        assert!(PlatformId::parse("codex").is_ok());
        assert!(PlatformId::parse("video").is_err());
    }

    async fn serve_manifest(bytes: Vec<u8>) -> (String, tokio::task::JoinHandle<()>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = axum::Router::new().route(
            "/plugin.json",
            axum::routing::get(move || {
                let bytes = bytes.clone();
                async move { bytes }
            }),
        );
        let task = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        (format!("http://{address}/plugin.json"), task)
    }

    async fn assert_advisory_url_install(digest: &str, warning: Option<&str>) {
        let (_dir, paths) = pack_fixture("url-pack").await;
        let (url, server) = serve_manifest(manifest_json("url-pack").into_bytes()).await;
        let result = PluginService::install_url(&paths, &url, digest).await;
        server.abort();
        let pack = result.expect("a hash must not block installation");
        assert_eq!(pack.id, "url-pack");
        assert_eq!(pack.source, "url");
        match warning {
            Some(message) => {
                assert_eq!(pack.warnings.len(), 1);
                assert!(pack.warnings[0].contains(message), "{:?}", pack.warnings);
            }
            None => assert!(pack.warnings.is_empty(), "{:?}", pack.warnings),
        }
        assert!(paths.plugins_dir.join("url-pack/plugin.json").is_file());
        assert!(PluginService::list(&paths).await.unwrap()[0].enabled);
    }

    #[tokio::test]
    async fn url_install_allows_missing_sha256() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        assert_advisory_url_install("", None).await;
        assert_advisory_url_install("  \n\t", None).await;
    }

    #[tokio::test]
    async fn url_install_warns_about_invalid_sha256_without_blocking() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        assert_advisory_url_install("not-a-sha256", Some("格式")).await;
    }

    #[tokio::test]
    async fn url_install_warns_about_mismatched_sha256_without_blocking() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        assert_advisory_url_install(&"0".repeat(64), Some("不匹配")).await;
    }

    #[tokio::test]
    async fn url_install_accepts_matching_sha256_case_insensitively() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        assert_advisory_url_install(
            "  FBEA59466D236BCF99B64D8A757EE8AFF5EA3330534FE90402663CA9A42344D6  ",
            None,
        )
        .await;
    }

    #[tokio::test]
    async fn url_install_still_rejects_invalid_or_oversized_manifests() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        for (bytes, code) in [
            (b"not json".to_vec(), "plugin.manifest_invalid_json"),
            (
                vec![b' '; MANIFEST_MAX_BYTES + 1],
                "plugin.manifest_too_large",
            ),
        ] {
            let (_dir, paths) = pack_fixture("url-pack").await;
            let (url, server) = serve_manifest(bytes).await;
            let result = PluginService::install_url(&paths, &url, "").await;
            server.abort();
            assert_eq!(result.unwrap_err().code(), code);
            assert!(!paths.plugins_dir.join("url-pack").exists());
        }
    }

    #[tokio::test]
    async fn sha256_verify_rejects_a_changed_file() {
        let _plugin_guard = crate::services::plugin_middleware::test_lock();
        let dir = tempdir().unwrap();
        let path = dir.path().join("manifest.json");
        tokio::fs::write(&path, b"hello").await.unwrap();
        let expected = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        let size = crate::services::pii_model::download::verify_sha256(&path, expected).unwrap();
        assert_eq!(size, 5);
        assert!(
            crate::services::pii_model::download::verify_sha256(&path, &"0".repeat(64)).is_err()
        );
    }
}
