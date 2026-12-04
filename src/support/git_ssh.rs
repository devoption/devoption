use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use laravel::context::Context as LaravelContext;
use russh::keys::{HashAlg, PrivateKey};
use russh::server::{self, Auth, ChannelOpenHandle, Msg, PublicKeyOffer, Server as _, Session, VerifiedPublicKey};
use russh::{Channel, ChannelId};
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::process::{ChildStdin, Command};

use crate::models::{SshKey, User};
use crate::support::git;
use crate::support::git_auth;

pub fn default_host_key_path() -> PathBuf {
    std::env::current_dir()
        .unwrap_or_default()
        .join("storage/ssh/host_ed25519")
}

pub async fn ensure_host_key(path: &Path) -> laravel::Result<PrivateKey> {
    if !path.exists() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .await
                .map_err(|err| laravel::Error::msg(format!("Failed to create SSH key directory: {err}")))?;
        }

        let path_str = path
            .to_str()
            .ok_or_else(|| laravel::Error::msg("SSH host key path is not valid UTF-8."))?;

        let output = Command::new("ssh-keygen")
            .args(["-t", "ed25519", "-N", "", "-q", "-f", path_str])
            .output()
            .await
            .map_err(|err| laravel::Error::msg(format!("Failed to run ssh-keygen: {err}")))?;

        if !output.status.success() {
            return Err(laravel::Error::msg(format!(
                "ssh-keygen failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
    }

    russh::keys::load_secret_key(path, None)
        .map_err(|err| laravel::Error::msg(format!("Failed to load SSH host key: {err}")))
}

pub async fn serve(bind_addr: SocketAddr, host_key_path: &Path) -> laravel::Result<()> {
    let host_key = ensure_host_key(host_key_path).await?;
    let listener = TcpListener::bind(bind_addr)
        .await
        .map_err(|err| laravel::Error::msg(format!("Failed to bind Git SSH server on {bind_addr}: {err}")))?;

    serve_on_listener(listener, host_key).await
}

pub async fn serve_on_listener(listener: TcpListener, host_key: PrivateKey) -> laravel::Result<()> {
    let context = LaravelContext::current()
        .ok_or_else(|| laravel::Error::msg("Git SSH server requires an active Laravel application context."))?;

    let config = Arc::new(server::Config {
        inactivity_timeout: Some(Duration::from_secs(300)),
        auth_rejection_time: Duration::from_millis(250),
        auth_rejection_time_initial: Some(Duration::from_millis(0)),
        keys: vec![host_key],
        ..Default::default()
    });

    let mut server = GitSshServer { context };
    server
        .run_on_socket(config, &listener)
        .await
        .map_err(|err| laravel::Error::msg(format!("Git SSH server error: {err}")))
}

#[derive(Clone)]
pub struct GitSshServer {
    context: LaravelContext,
}

impl server::Server for GitSshServer {
    type Handler = GitSshHandler;

    fn new_client(&mut self, _peer_addr: Option<SocketAddr>) -> Self::Handler {
        GitSshHandler {
            context: self.context.clone(),
            user: None,
            channels: HashMap::new(),
        }
    }
}

pub struct GitSshHandler {
    context: LaravelContext,
    user: Option<User>,
    channels: HashMap<ChannelId, ChildStdin>,
}

impl server::Handler for GitSshHandler {
    type Error = russh::Error;

    async fn auth_publickey_offered(&mut self, user: &str, key: PublicKeyOffer<'_>) -> Result<Auth, Self::Error> {
        if user != "git" {
            return Ok(Auth::reject());
        }

        let fingerprint = key.public_key.fingerprint(HashAlg::Sha256).to_string();
        let found = self
            .context
            .clone()
            .scope(async { SshKey::find_by_fingerprint(&fingerprint).await })
            .await;

        match found {
            Ok(Some(_)) => Ok(Auth::Accept),
            _ => Ok(Auth::reject()),
        }
    }

    async fn auth_publickey(&mut self, user: &str, key: VerifiedPublicKey<'_>) -> Result<Auth, Self::Error> {
        if user != "git" {
            return Ok(Auth::reject());
        }

        let fingerprint = key.public_key.fingerprint(HashAlg::Sha256).to_string();
        let authenticated = self
            .context
            .clone()
            .scope(async { SshKey::authenticate_fingerprint(&fingerprint).await })
            .await;

        match authenticated {
            Ok(Some((authenticated_user, _ssh_key))) => {
                self.user = Some(authenticated_user);
                Ok(Auth::Accept)
            }
            _ => Ok(Auth::reject()),
        }
    }

    async fn channel_open_session(
        &mut self,
        _channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }

    async fn shell_request(&mut self, channel: ChannelId, session: &mut Session) -> Result<(), Self::Error> {
        let greeting = match &self.user {
            Some(user) => format!(
                "Hi {}! You've successfully authenticated, but DevOption does not provide interactive shell access.\r\n",
                user.name()
            ),
            None => "Authentication required.\r\n".to_owned(),
        };

        let _ = session.channel_success(channel);
        let _ = session.data(channel, greeting);
        let _ = session.exit_status_request(channel, 0);
        let _ = session.eof(channel);
        let _ = session.close(channel);
        Ok(())
    }

    async fn exec_request(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let Some(user) = self.user.clone() else {
            let _ = session.channel_failure(channel);
            let _ = session.close(channel);
            return Ok(());
        };

        let raw_command = String::from_utf8_lossy(data);
        let Some((service, repo_path)) = git_auth::parse_ssh_git_command(&raw_command) else {
            let _ = session.channel_success(channel);
            let _ = session.extended_data(
                channel,
                1,
                "ERROR: Only git-upload-pack and git-receive-pack commands are permitted.\n",
            );
            let _ = session.exit_status_request(channel, 1);
            let _ = session.eof(channel);
            let _ = session.close(channel);
            return Ok(());
        };

        let authorized = self
            .context
            .clone()
            .scope(async {
                let repo = git_auth::authorize_git_access(&user, &repo_path, service, None).await?;
                Ok::<_, laravel::Error>(repo.map(|r| git::bare_repo_path(r.storage_key)))
            })
            .await;

        let bare_path = match authorized {
            Ok(Some(path)) => path,
            _ => {
                let _ = session.channel_success(channel);
                let _ = session.extended_data(channel, 1, "ERROR: Repository not found or you do not have access.\n");
                let _ = session.exit_status_request(channel, 1);
                let _ = session.eof(channel);
                let _ = session.close(channel);
                return Ok(());
            }
        };

        let mut child = match Command::new("git")
            .args([service.subcommand(), bare_path.to_str().unwrap_or_default()])
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(err) => {
                let _ = session.channel_success(channel);
                let _ = session.extended_data(channel, 1, format!("ERROR: Failed to start Git service: {err}\n"));
                let _ = session.exit_status_request(channel, 1);
                let _ = session.eof(channel);
                let _ = session.close(channel);
                return Ok(());
            }
        };

        let _ = session.channel_success(channel);

        if let Some(stdin) = child.stdin.take() {
            self.channels.insert(channel, stdin);
        }

        let mut stdout = child.stdout.take();
        let mut stderr = child.stderr.take();
        let handle = session.handle();

        tokio::spawn(async move {
            let stdout_handle = handle.clone();
            let stdout_task = tokio::spawn(async move {
                if let Some(mut reader) = stdout.take() {
                    let mut buf = vec![0u8; 32 * 1024];
                    while let Ok(n) = reader.read(&mut buf).await {
                        if n == 0 {
                            break;
                        }
                        if stdout_handle.data(channel, buf[..n].to_vec()).await.is_err() {
                            break;
                        }
                    }
                }
            });

            let stderr_handle = handle.clone();
            let stderr_task = tokio::spawn(async move {
                if let Some(mut reader) = stderr.take() {
                    let mut buf = vec![0u8; 8 * 1024];
                    while let Ok(n) = reader.read(&mut buf).await {
                        if n == 0 {
                            break;
                        }
                        if stderr_handle
                            .extended_data(channel, 1, buf[..n].to_vec())
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                }
            });

            let _ = tokio::join!(stdout_task, stderr_task);

            let exit_code = match child.wait().await {
                Ok(status) => status.code().unwrap_or(1) as u32,
                Err(_) => 1,
            };

            let _ = handle.exit_status_request(channel, exit_code).await;
            let _ = handle.eof(channel).await;
            let _ = handle.close(channel).await;
        });

        Ok(())
    }

    async fn data(&mut self, channel: ChannelId, data: &[u8], _session: &mut Session) -> Result<(), Self::Error> {
        if let Some(stdin) = self.channels.get_mut(&channel)
            && stdin.write_all(data).await.is_err()
        {
            self.channels.remove(&channel);
        }

        Ok(())
    }

    async fn channel_eof(&mut self, channel: ChannelId, _session: &mut Session) -> Result<(), Self::Error> {
        if let Some(mut stdin) = self.channels.remove(&channel) {
            let _ = stdin.shutdown().await;
        }

        Ok(())
    }
}
