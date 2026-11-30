use super::super::{
    oauth_error,
    process::{LoginInfo, LoginProcess},
    CodexOAuthMethod, OAuthVendor,
};
use super::{claude_authorization_url, claude_token, grok_authorization_url, grok_credential};
use crate::error::AppError;
use std::{path::PathBuf, process::Stdio, time::Duration};
use tempfile::TempDir;
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::{Child, Command},
    sync::mpsc,
    task::JoinHandle,
};
const MAX_OUTPUT: usize = 1024 * 1024;
fn failed() -> AppError {
    oauth_error(
        "oauth.cli_failed",
        "官方 CLI 授权失败或未返回凭证，请更新 CLI 后重试；已有登录不会被修改。",
    )
}
pub(super) struct CliLogin {
    vendor: OAuthVendor,
    executable: PathBuf,
    home: Option<TempDir>,
    child: Option<Child>,
    terminal: Option<super::terminal::TerminalChild>,
    readers: Vec<JoinHandle<()>>,
    output: mpsc::Receiver<Result<String, ()>>,
    token: Option<String>,
}
impl CliLogin {
    pub(super) fn new(vendor: OAuthVendor, executable: PathBuf) -> Result<Self, AppError> {
        let home = tempfile::Builder::new()
            .prefix("ai-switch-subscription-oauth-")
            .tempdir()
            .map_err(|_| failed())?;
        let (_, output) = mpsc::channel(8);
        Ok(Self {
            vendor,
            executable,
            home: Some(home),
            child: None,
            terminal: None,
            readers: Vec::new(),
            output,
            token: None,
        })
    }
    fn command(&self) -> Result<Command, AppError> {
        let home = self.home.as_ref().ok_or_else(failed)?.path();
        let mut command = if self.executable.extension().is_some_and(|ext| ext == "js") {
            let node = super::node_for_script(&self.executable).ok_or_else(failed)?;
            let mut command = Command::new(node);
            command.arg(&self.executable);
            command
        } else {
            Command::new(&self.executable)
        };
        command
            .current_dir(home)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if self.vendor == OAuthVendor::Claude {
            command
                .arg("setup-token")
                .env("CLAUDE_CONFIG_DIR", home)
                .env("DISABLE_AUTOUPDATER", "1");
        } else {
            command
                .args(["login", "--oauth"])
                .env("GROK_HOME", home)
                .env("GROK_AUTH_PATH", home.join("auth.json"));
            // Never run an inherited external auth-provider command or arbitrary IdP.
            for key in [
                "GROK_AUTH_PROVIDER_COMMAND",
                "GROK_OIDC_ISSUER",
                "GROK_OIDC_CLIENT_ID",
                "GROK_OAUTH2_ISSUER",
                "GROK_OAUTH2_CLIENT_ID",
                "GROK_LOCAL_AUTH",
                "GROK_AUTH",
                "GROK_CODE_XAI_API_KEY",
                "GROK_CONFIG",
                "GROK_CONFIG_PATH",
                "GROK_FORCE_LOGIN_TEAM_ID",
                "GROK_LOGIN_DEVICE_FLOW",
            ] {
                command.env_remove(key);
            }
        }
        for key in [
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_AUTH_TOKEN",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "XAI_API_KEY",
            "GROK_API_KEY",
            "GROK_AUTH_TOKEN",
            "CLAUDE_CODE_USE_BEDROCK",
            "CLAUDE_CODE_USE_VERTEX",
            "CLAUDE_CODE_USE_FOUNDRY",
            "ANTHROPIC_BASE_URL",
        ] {
            command.env_remove(key);
        }
        if let Some(proxy) = crate::services::proxy_service::configured_proxy() {
            for key in [
                "HTTP_PROXY",
                "HTTPS_PROXY",
                "ALL_PROXY",
                "http_proxy",
                "https_proxy",
                "all_proxy",
            ] {
                command.env(key, &proxy);
            }
        }
        #[cfg(windows)]
        command.creation_flags(0x08000000);
        #[cfg(unix)]
        command.process_group(0);
        Ok(command)
    }
    fn launch_command(&mut self, mut command: Command) -> Result<(), AppError> {
        let (tx, output) = mpsc::channel(8);
        self.output = output;
        if self.vendor == OAuthVendor::Claude {
            let (terminal, stdout) = super::terminal::spawn(&mut command).map_err(|_| failed())?;
            self.readers = vec![read_output(stdout, tx)];
            self.terminal = Some(terminal);
        } else {
            let mut child = command.spawn().map_err(|_| failed())?;
            let stdout = child.stdout.take().ok_or_else(failed)?;
            let stderr = child.stderr.take().ok_or_else(failed)?;
            self.readers = vec![read_output(stdout, tx.clone()), read_output(stderr, tx)];
            self.child = Some(child);
        }
        Ok(())
    }
    async fn next_output(&mut self) -> Result<Option<String>, AppError> {
        match self.output.recv().await {
            Some(Ok(line)) => Ok(Some(line)),
            Some(Err(())) => Err(failed()),
            None => Ok(None),
        }
    }
}
fn read_output<R: AsyncRead + Unpin + Send + 'static>(
    mut reader: R,
    tx: mpsc::Sender<Result<String, ()>>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut total = 0;
        let mut pending = Vec::new();
        let mut chunk = [0; 2048];
        loop {
            match reader.read(&mut chunk).await {
                Ok(0) => {
                    if !pending.is_empty() {
                        let _ = tx
                            .send(Ok(String::from_utf8_lossy(&pending).into_owned()))
                            .await;
                    }
                    break;
                }
                Ok(n) => {
                    total += n;
                    if total > MAX_OUTPUT {
                        let _ = tx.send(Err(())).await;
                        break;
                    }
                    for &byte in &chunk[..n] {
                        pending.push(byte);
                        if byte == b'\n' || byte == b'\r' {
                            if tx
                                .send(Ok(String::from_utf8_lossy(&pending).into_owned()))
                                .await
                                .is_err()
                            {
                                return;
                            }
                            pending.clear();
                        }
                    }
                }
                Err(error) if cfg!(unix) && error.raw_os_error() == Some(5) => {
                    if !pending.is_empty() {
                        let _ = tx
                            .send(Ok(String::from_utf8_lossy(&pending).into_owned()))
                            .await;
                    }
                    break;
                }
                Err(_) => {
                    let _ = tx.send(Err(())).await;
                    break;
                }
            }
        }
    })
}
#[async_trait::async_trait]
impl LoginProcess for CliLogin {
    async fn start_login(&mut self, method: CodexOAuthMethod) -> Result<LoginInfo, AppError> {
        if method != CodexOAuthMethod::Browser {
            return Err(oauth_error(
                "oauth.unsupported_method",
                "此厂商当前仅支持浏览器 OAuth 授权",
            ));
        }
        self.launch_command(self.command()?)?;
        let find_url = async {
            while let Some(line) = self.next_output().await? {
                if self.vendor == OAuthVendor::Claude {
                    self.token = claude_token(&line).or(self.token.take());
                }
                let url = if self.vendor == OAuthVendor::Claude {
                    claude_authorization_url(&line)
                } else {
                    grok_authorization_url(&line)
                };
                if let Some(authorization_url) = url {
                    return Ok(LoginInfo {
                        login_id: uuid::Uuid::new_v4().to_string(),
                        authorization_url,
                        user_code: None,
                        client_id: None,
                    });
                }
            }
            Err(failed())
        };
        tokio::time::timeout(Duration::from_secs(45), find_url)
            .await
            .map_err(|_| {
                oauth_error(
                    "oauth.cli_start_timeout",
                    "CLI 未及时返回授权地址，请检查 CLI 版本和网络后重试",
                )
            })?
    }
    async fn wait_for_login(&mut self) -> Result<(), AppError> {
        if self.terminal.is_some() {
            let success = loop {
                tokio::select! {
                    result = self.terminal.as_mut().ok_or_else(failed)?.wait() => break result.map_err(|_| failed())?,
                    line = self.output.recv() => match line {
                        Some(Ok(line)) => { self.token = claude_token(&line).or(self.token.take()); }
                        _ => return Err(failed()),
                    }
                }
            };
            // ConPTY closes only after process exit. Drain concurrently with its final screen flush.
            let closing = self.terminal.as_mut().ok_or_else(failed)?.close(false);
            tokio::pin!(closing);
            loop {
                tokio::select! {
                    result = &mut closing => { result.map_err(|_| failed())?; break; }
                    line = self.output.recv() => match line {
                        Some(Ok(line)) => { self.token = claude_token(&line).or(self.token.take()); }
                        Some(Err(())) => return Err(failed()),
                        None => { (&mut closing).await.map_err(|_| failed())?; break; }
                    }
                }
            }
            while let Some(line) = self.output.recv().await {
                if let Ok(line) = line {
                    self.token = claude_token(&line).or(self.token.take());
                } else {
                    return Err(failed());
                }
            }
            if !success || self.token.is_none() {
                return Err(failed());
            }
            return Ok(());
        }
        while let Some(_line) = self.next_output().await? {}
        if !self
            .child
            .as_mut()
            .ok_or_else(failed)?
            .wait()
            .await
            .map_err(|_| failed())?
            .success()
        {
            return Err(failed());
        }
        Ok(())
    }
    async fn read_auth_json(&self) -> Result<String, AppError> {
        if self.vendor == OAuthVendor::Claude {
            return Ok(serde_json::json!({"type":"claude", "access_token":self.token.as_ref().ok_or_else(failed)?, "auth_kind":"oauth", "name":"Claude OAuth", "token_source":"claude_setup_token"}).to_string());
        }
        let path = self
            .home
            .as_ref()
            .ok_or_else(failed)?
            .path()
            .join("auth.json");
        if tokio::fs::metadata(&path)
            .await
            .map_err(|_| failed())?
            .len()
            > MAX_OUTPUT as u64
        {
            return Err(failed());
        }
        let text = tokio::fs::read_to_string(path)
            .await
            .map_err(|_| failed())?;
        Ok(grok_credential(&text)?.to_string())
    }
    async fn cleanup(mut self: Box<Self>, _cancel_login: bool) -> Result<(), AppError> {
        // Closing the receiver releases a reader blocked on a full output queue before PTY shutdown.
        self.output.close();
        if let Some(terminal) = self.terminal.as_mut() {
            terminal.close(true).await.map_err(|_| failed())?;
        }
        self.terminal = None;
        if let Some(mut child) = self.child.take() {
            if child.try_wait().ok().flatten().is_none() {
                #[cfg(unix)]
                if let Some(pid) = child.id() {
                    unsafe {
                        libc::kill(-(pid as i32), libc::SIGKILL);
                    }
                }
                let _ = child.kill().await;
                let _ = child.wait().await;
            }
        }
        for reader in self.readers.drain(..) {
            reader.abort();
            let _ = reader.await;
        }
        self.token = None;
        let home = self.home.take().ok_or_else(failed)?;
        let path = home.path().to_path_buf();
        for attempt in 0..20 {
            match tokio::fs::remove_dir_all(&path).await {
                Ok(()) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(_) if attempt < 19 => tokio::time::sleep(Duration::from_millis(100)).await,
                Err(_) => break,
            }
        }
        Err(oauth_error(
            "oauth.cleanup_failed",
            "临时授权目录未能完全清理，请重启 AI Switch 后重试。",
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grok_command_overrides_sensitive_storage_and_never_uses_a_shell() {
        let login = CliLogin::new(OAuthVendor::Grok, PathBuf::from("grok.exe")).unwrap();
        let command = login.command().unwrap();
        let command = command.as_std();
        assert_eq!(command.get_program(), "grok.exe");
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["login", "--oauth"]);
        for key in ["GROK_HOME", "GROK_AUTH_PATH"] {
            let value = command
                .get_envs()
                .find(|(k, _)| *k == key)
                .unwrap()
                .1
                .unwrap();
            assert!(PathBuf::from(value).starts_with(login.home.as_ref().unwrap().path()));
        }
        for key in [
            "GROK_AUTH_PROVIDER_COMMAND",
            "GROK_AUTH",
            "GROK_CODE_XAI_API_KEY",
        ] {
            assert!(
                command.get_envs().any(|(k, v)| k == key && v.is_none()),
                "{key} must not leak into the isolated login process"
            );
        }
    }
    #[tokio::test]
    async fn cleanup_removes_only_its_isolated_directory() {
        let login = CliLogin::new(OAuthVendor::Claude, PathBuf::from("claude")).unwrap();
        let path = login.home.as_ref().unwrap().path().to_path_buf();
        std::fs::write(path.join("token"), "fixture").unwrap();
        Box::new(login).cleanup(true).await.unwrap();
        assert!(!path.exists());
    }
}

#[cfg(all(test, windows))]
mod node_command_tests {
    use super::*;
    #[test]
    fn official_claude_js_is_run_by_native_node_not_by_cmd_or_powershell() {
        let temp = tempfile::tempdir().unwrap();
        let entry = temp
            .path()
            .join("node_modules/@anthropic-ai/claude-code/cli.js");
        std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
        std::fs::write(&entry, "fixture").unwrap();
        let node = temp.path().join("node.exe");
        std::fs::write(&node, "fixture").unwrap();
        let login = CliLogin::new(OAuthVendor::Claude, entry.clone()).unwrap();
        let command = login.command().unwrap();
        let command = command.as_std();
        assert_eq!(command.get_program(), node.as_os_str());
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            [entry.as_os_str(), std::ffi::OsStr::new("setup-token")]
        );
    }
}

#[cfg(test)]
mod terminal_login_tests {
    use super::*;
    #[tokio::test]
    async fn claude_terminal_capture_stages_access_token_then_cleans_up_without_real_auth() {
        let mut login =
            CliLogin::new(OAuthVendor::Claude, std::env::current_exe().unwrap()).unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["terminal_fixture_child", "--ignored", "--nocapture"])
            .env("AI_SWITCH_PTY_FIXTURE", "1");
        login.launch_command(command).unwrap();
        tokio::time::timeout(Duration::from_secs(10), login.wait_for_login())
            .await
            .unwrap()
            .unwrap();
        let raw = login.read_auth_json().await.unwrap();
        let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(value["type"], "claude");
        assert_eq!(
            value["access_token"],
            "sk-ant-oat01-fixture_abcdefghijklmnopqrstuvwxyz123456"
        );
        assert!(value.get("refresh_token").is_none());
        let home = login.home.as_ref().unwrap().path().to_path_buf();
        Box::new(login).cleanup(false).await.unwrap();
        assert!(!home.exists());
    }
}
