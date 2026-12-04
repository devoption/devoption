use std::net::{IpAddr, SocketAddr};
use std::process::Stdio;

use laravel::console::{Console, command};
use tokio::process::Command;

use crate::models::{SshKey, User};
use crate::support::{git, git_auth, git_ssh};

/// Start the embedded Git SSH server (russh) for cloning and pushing repositories over SSH.
#[command("git:ssh-serve")]
pub async fn ssh_serve(
    /// Host IP to bind (defaults to GIT_SSH_HOST or 127.0.0.1).
    #[arg(long)]
    host: Option<String>,
    /// TCP port to bind (defaults to GIT_SSH_PORT or 2222).
    #[arg(long)]
    port: Option<u16>,
    console: &mut Console,
) -> laravel::Result<()> {
    let host_str = host
        .or_else(|| std::env::var("GIT_SSH_HOST").ok())
        .unwrap_or_else(|| "127.0.0.1".to_owned());
    let port = port
        .or_else(|| std::env::var("GIT_SSH_PORT").ok().and_then(|v| v.parse::<u16>().ok()))
        .unwrap_or(2222);

    let ip: IpAddr = host_str
        .parse()
        .map_err(|_| laravel::Error::msg(format!("Invalid GIT_SSH_HOST IP address `{host_str}`.")))?;
    let bind_addr = SocketAddr::new(ip, port);
    let host_key_path = git_ssh::default_host_key_path();

    console.info(format!("Git SSH server listening on {bind_addr}"));
    git_ssh::serve(bind_addr, &host_key_path).await
}

/// OpenSSH AuthorizedKeysCommand hook for sharing host port 22 via `Match User git`.
///
/// Example `/etc/ssh/sshd_config`:
/// ```text
/// Match User git
///     AuthorizedKeysCommand /usr/local/bin/devoption git:authorized-keys %t %k
///     AuthorizedKeysCommandUser git
/// ```
#[command("git:authorized-keys")]
pub async fn authorized_keys(
    /// SSH key type (`%t` from sshd, e.g. `ssh-ed25519`).
    key_type: String,
    /// Base64 public key blob (`%k` from sshd).
    key_blob: String,
) -> laravel::Result<()> {
    let candidate = format!("{} {}", key_type.trim(), key_blob.trim());
    let Ok(parsed) = SshKey::parse_openssh(&candidate) else {
        return Ok(());
    };

    let Some(ssh_key) = SshKey::find_by_fingerprint(&parsed.fingerprint).await? else {
        return Ok(());
    };

    let Some(user) = User::find(ssh_key.user_id).await? else {
        return Ok(());
    };

    if !user.has_access().await? {
        return Ok(());
    }

    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "devoption".to_owned());

    println!(
        "command=\"{exe} git:shell {}\",no-port-forwarding,no-X11-forwarding,no-agent-forwarding,no-pty {}",
        ssh_key.id, ssh_key.public_key
    );

    Ok(())
}

/// OpenSSH forced-command Git shell invoked by `git:authorized-keys` for a verified SSH key ID.
#[command("git:shell")]
pub async fn git_shell(
    /// The verified SSH key record ID.
    key_id: u64,
) -> laravel::Result<u8> {
    let Some(ssh_key) = SshKey::find(key_id).await? else {
        eprintln!("ERROR: SSH key not found.");
        return Ok(1);
    };

    let Some((user, _)) = SshKey::authenticate_fingerprint(&ssh_key.fingerprint).await? else {
        eprintln!("ERROR: Account is not authorized.");
        return Ok(1);
    };

    let original_cmd = std::env::var("SSH_ORIGINAL_COMMAND").unwrap_or_default();
    if original_cmd.trim().is_empty() {
        eprintln!(
            "Hi {}! You've successfully authenticated, but DevOption does not provide interactive shell access.",
            user.name()
        );
        return Ok(0);
    }

    let Some((service, repo_path)) = git_auth::parse_ssh_git_command(&original_cmd) else {
        eprintln!("ERROR: Only git-upload-pack and git-receive-pack commands are permitted.");
        return Ok(1);
    };

    let Some(repository) = git_auth::authorize_git_access(&user, &repo_path, service, None).await? else {
        eprintln!("ERROR: Repository not found or you do not have access.");
        return Ok(1);
    };

    let bare_path = git::bare_repo_path(repository.storage_key);
    let status = Command::new("git")
        .args([service.subcommand(), bare_path.to_str().unwrap_or_default()])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .await
        .map_err(|err| laravel::Error::msg(format!("Failed to execute git: {err}")))?;

    Ok(status.code().unwrap_or(1) as u8)
}
