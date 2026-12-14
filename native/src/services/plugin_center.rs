//! The plugin center is a projection of existing account configurations. Neither
//! this read model nor the marketplace is consulted in the gateway hot path.
use crate::database::repositories::route_credential_repository::{
    database_error, RouteCredentialRepository,
};
use crate::database::repositories::route_pool_repository::UNIFIED_POOL_PLATFORM;
use crate::error::AppError;
use crate::models::pipeline::{
    resolve_pipeline, validate_pipeline, PipelineConfig, PipelineMode, PluginInstance,
    PIPELINE_VERSION,
};
use crate::services::{
    builtin_plugins::{self, PluginLane},
    provider_account::stale,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use std::collections::BTreeSet;

#[derive(Serialize)]
pub struct AccountUsage {
    id: String,
    name: String,
    provider: String,
    revision: String,
    editable: bool,
    enabled: BTreeSet<String>,
    disabled: BTreeSet<String>,
    bypassed: Vec<&'static str>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinToggle {
    id: String,
    plugin_id: String,
    revision: String,
    enabled: bool,
}

fn invalid(code: &'static str, message: &str) -> AppError {
    AppError::Validation {
        code,
        message: message.into(),
        details: None,
        recoverable: true,
    }
}

fn revision(id: &str, provider: &str, updated: &str, raw: &str) -> String {
    let mut digest = Sha256::new();
    for field in [id, provider, updated, raw] {
        digest.update((field.len() as u64).to_be_bytes());
        digest.update(field.as_bytes());
    }
    format!("{:x}", digest.finalize())
}

/// The runtime can fall back to legacy defaults, but an editor must never
/// silently replace a newer or malformed pipeline with those defaults.
pub(crate) fn editable_pipeline(config: &Value) -> Result<PipelineConfig, AppError> {
    let unsupported = || {
        invalid(
            "plugin.pipeline_invalid",
            "账号处理链版本或配置异常，请在账号中检查。",
        )
    };
    if !config.is_object() {
        return Err(unsupported());
    }
    if let Some(raw) = config.get("pipeline") {
        let original: PipelineConfig =
            serde_json::from_value(raw.clone()).map_err(|_| unsupported())?;
        if !matches!(original.version, 1 | PIPELINE_VERSION) || original.catalog_revision > 1 {
            return Err(unsupported());
        }
        for lane in [&original.request, &original.response, &original.recovery] {
            let mut seen = BTreeSet::new();
            if lane
                .chain
                .iter()
                .any(|p| !p.config.is_object() || !seen.insert(&p.id))
            {
                return Err(unsupported());
            }
        }
    }
    Ok(resolve_pipeline(&config.to_string()))
}

fn summarize(id: String, name: String, provider: String, updated: &str, raw: &str) -> AccountUsage {
    let mut item = AccountUsage {
        revision: revision(&id, &provider, updated, raw),
        id,
        name,
        provider,
        editable: false,
        enabled: BTreeSet::new(),
        disabled: BTreeSet::new(),
        bypassed: vec![],
    };
    let Ok(cfg) = serde_json::from_str::<Value>(raw) else {
        return item;
    };
    let Ok(pipeline) = editable_pipeline(&cfg) else {
        return item;
    };
    item.editable = true;
    for (name, lane) in [
        ("request", pipeline.request),
        ("response", pipeline.response),
        ("recovery", pipeline.recovery),
    ] {
        if lane.mode == PipelineMode::Passthrough {
            item.bypassed.push(name);
        }
        for plugin in lane.chain {
            if !plugin.enabled {
                item.disabled.insert(plugin.id);
            } else if lane.mode == PipelineMode::Process {
                item.enabled.insert(plugin.id);
            }
        }
    }
    item
}

pub async fn usage(pool: &SqlitePool) -> Result<Vec<AccountUsage>, AppError> {
    use futures_util::TryStreamExt;
    // Do not query secret_payload_json, or serialize account config to the UI.
    let mut rows = sqlx::query_as::<_, (String, String, String, String, String)>(
        "SELECT id, display_name, provider, updated_at, config_json FROM route_credentials
         WHERE platform = ? AND archived_at IS NULL AND status != 'revoked' ORDER BY display_name, id",
    ).bind(UNIFIED_POOL_PLATFORM).fetch(pool);
    let mut result = Vec::new();
    while let Some((id, name, provider, updated, raw)) = rows
        .try_next()
        .await
        .map_err(|e| database_error("database.plugin_usage", "Could not read plugin usage", e))?
    {
        result.push(summarize(id, name, provider, &updated, &raw));
    }
    Ok(result)
}

/// Config updates and template materialization use exactly the same toggle.
/// No other stage, instance, or per-account parameter is reconstructed.
pub(crate) fn toggle_instance(
    lane: &mut crate::models::pipeline::DirectionConfig,
    plugin: &builtin_plugins::BuiltinPluginDescriptor,
    enabled: bool,
) -> Result<(), AppError> {
    if lane.mode == PipelineMode::Passthrough {
        return Err(invalid(
            "plugin.lane_bypassed",
            "该方向已透传，请先在账号高级设置中调整。",
        ));
    }
    if let Some(item) = lane.chain.iter_mut().find(|p| p.id == plugin.id) {
        item.enabled = enabled;
    } else if enabled {
        lane.chain.push(PluginInstance {
            id: plugin.id.clone(),
            enabled,
            config: plugin
                .defaults
                .as_object()
                .cloned()
                .unwrap_or_default()
                .into(),
        });
    }
    Ok(())
}

pub async fn toggle(pool: &SqlitePool, input: BuiltinToggle) -> Result<AccountUsage, AppError> {
    let plugin = builtin_plugins::get(&input.plugin_id)
        .ok_or_else(|| invalid("plugin.not_builtin", "只能在此管理内置插件。"))?;
    let _guard = crate::services::plugin_actions::LIFECYCLE.read().await;
    let row = RouteCredentialRepository::get(pool, &input.id).await?;
    if row.platform != UNIFIED_POOL_PLATFORM
        || row.archived_at.is_some()
        || row.status == "revoked"
        || input.revision != revision(&row.id, &row.provider, &row.updated_at, &row.config_json)
    {
        return Err(stale());
    }
    let mut cfg: Value = serde_json::from_str(&row.config_json)?;
    let mut pipeline = editable_pipeline(&cfg)?;
    let lanes: &mut [_] = match plugin.lane {
        PluginLane::Request => &mut [&mut pipeline.request],
        PluginLane::Response => &mut [&mut pipeline.response],
        PluginLane::Recovery => &mut [&mut pipeline.recovery],
        PluginLane::Both => &mut [&mut pipeline.request, &mut pipeline.response],
    };
    for lane in lanes {
        toggle_instance(lane, &plugin, input.enabled)?;
    }
    validate_pipeline(&pipeline)?;
    cfg["pipeline"] = serde_json::to_value(pipeline)?;
    cfg.as_object_mut()
        .expect("checked object")
        .remove("headers");
    let raw = cfg.to_string();
    let updated =
        RouteCredentialRepository::save_reviewed_config(pool, &row, &row.provider, &raw).await?;
    Ok(summarize(
        row.id,
        row.display_name,
        row.provider,
        &updated,
        &raw,
    ))
}
