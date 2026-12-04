use app::models::{PersonalAccessToken, Repository, SshKey, TokenScope, User};
use app::support::{git, git_ssh};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use laravel::str;
use laravel::testing::prelude::*;
use tokio::fs;
use tokio::net::TcpListener;
use tokio::process::Command;

async fn generate_temp_ssh_keypair() -> laravel::Result<(std::path::PathBuf, String)> {
    let dir = std::env::temp_dir().join(format!("devoption-test-key-{}", str::uuid7()));
    fs::create_dir_all(&dir)
        .await
        .map_err(|err| laravel::Error::msg(err.to_string()))?;
    let priv_path = dir.join("id_ed25519");

    let status = Command::new("ssh-keygen")
        .args(["-t", "ed25519", "-N", "", "-q", "-f", priv_path.to_str().unwrap()])
        .status()
        .await
        .map_err(|err| laravel::Error::msg(err.to_string()))?;
    assert!(status.success(), "ssh-keygen should succeed");

    let pub_key = fs::read_to_string(dir.join("id_ed25519.pub"))
        .await
        .map_err(|err| laravel::Error::msg(err.to_string()))?;

    Ok((dir, pub_key))
}

#[laravel::test]
async fn users_can_manage_ssh_keys_and_personal_access_tokens_in_profile(app: Application) -> laravel::Result<()> {
    let user = User::factory().member().create().await?;
    let other = User::factory().member().create().await?;
    let (key_dir, pub_key) = generate_temp_ssh_keypair().await?;

    // Invalid SSH key is rejected.
    app.post("/settings/ssh-keys")
        .acting_as(&user)
        .form([("title", "Broken"), ("public_key", "not-a-valid-key")])
        .await
        .assert_redirect()
        .assert_invalid(&["public_key"]);

    // Valid SSH key is stored with SHA256 fingerprint.
    app.post("/settings/ssh-keys")
        .acting_as(&user)
        .form([("title", "Work Laptop"), ("public_key", pub_key.trim())])
        .await
        .assert_redirect();

    let key = SshKey::first_where(SshKey::user_id.eq(user.id))
        .await?
        .expect("ssh key should be saved");
    assert_eq!(key.algorithm, "ssh-ed25519");
    assert!(key.fingerprint.starts_with("SHA256:"));

    // Duplicate SSH key is rejected.
    app.post("/settings/ssh-keys")
        .acting_as(&other)
        .form([("title", "Duplicate"), ("public_key", pub_key.trim())])
        .await
        .assert_redirect()
        .assert_invalid(&["public_key"]);

    // Another user cannot remove someone else's key.
    app.delete(format!("/settings/ssh-keys/{}", key.id))
        .acting_as(&other)
        .await
        .assert_not_found();

    // Owner can remove their key.
    app.delete(format!("/settings/ssh-keys/{}", key.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    app.assert_model_missing(&key).await;

    // Personal access token creation & revocation.
    let create_token = app
        .post("/settings/tokens")
        .acting_as(&user)
        .json(json!({ "name": "CI Runner", "access": "write", "expires_in_days": 30 }))
        .await;
    create_token.assert_redirect();

    let token = PersonalAccessToken::first_where(PersonalAccessToken::user_id.eq(user.id))
        .await?
        .expect("token should exist");
    assert!(token.can_write_git());
    assert!(token.expires_at.is_some());

    app.delete(format!("/settings/tokens/{}", token.id))
        .acting_as(&other)
        .await
        .assert_not_found();

    app.delete(format!("/settings/tokens/{}", token.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    app.assert_model_missing(&token).await;

    let _ = fs::remove_dir_all(key_dir).await;
    Ok(())
}

#[laravel::test]
async fn git_smart_http_enforces_token_scopes_and_repository_permissions(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().member().create().await?;
    let outsider = User::factory().member().create().await?;

    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({ "name": "DevOption", "owner_id": owner.id }))
        .await
        .assert_redirect_to("/devoption");

    app.post("/devoption/-/projects")
        .acting_as(&owner)
        .json(json!({
            "name": "Platform",
            "slug": "platform",
            "create_initial_repo": true,
            "repo_name": "devoption.io",
            "repo_slug": "devoption.io",
            "repo_kind": "laravel_rust_app",
            "initialize_template": true,
        }))
        .await
        .assert_redirect_to("/devoption/-/projects/platform");

    let repo = Repository::find_by_full_path("devoption/devoption.io")
        .await?
        .expect("repo should exist");

    let (_, read_token) = PersonalAccessToken::issue(&owner, "Read Only", vec![TokenScope::GitRead], None).await?;
    let (_, write_token) = PersonalAccessToken::issue(
        &owner,
        "Read Write",
        vec![TokenScope::GitRead, TokenScope::GitWrite],
        None,
    )
    .await?;
    let (_, outsider_token) = PersonalAccessToken::issue(
        &outsider,
        "Outsider",
        vec![TokenScope::GitRead, TokenScope::GitWrite],
        None,
    )
    .await?;

    // Unauthenticated Git Smart HTTP receives 401 Basic challenge.
    app.get("/devoption/devoption.io.git/info/refs?service=git-upload-pack")
        .await
        .assert_status(401)
        .assert_header("www-authenticate", "Basic realm=\"DevOption Git\"");

    // Outsider PAT is denied.
    let outsider_auth = format!("Basic {}", BASE64.encode(format!("git:{outsider_token}")));
    app.get("/devoption/devoption.io.git/info/refs?service=git-upload-pack")
        .header("authorization", outsider_auth.as_str())
        .await
        .assert_forbidden();

    // Read-only PAT can fetch upload-pack refs, but is forbidden from receive-pack (push).
    let read_auth = format!("Basic {}", BASE64.encode(format!("git:{read_token}")));
    let info_refs = app
        .get("/devoption/devoption.io.git/info/refs?service=git-upload-pack")
        .header("authorization", read_auth.as_str())
        .await;
    info_refs
        .assert_ok()
        .assert_header("content-type", "application/x-git-upload-pack-advertisement");
    let body = info_refs.text();
    assert!(body.contains("# service=git-upload-pack"));
    assert!(body.contains("refs/heads/main"));

    app.get("/devoption/devoption.io.git/info/refs?service=git-receive-pack")
        .header("authorization", read_auth.as_str())
        .await
        .assert_forbidden();

    // Read+write PAT can advertise receive-pack refs.
    let write_auth = format!("Basic {}", BASE64.encode(format!("git:{write_token}")));
    let push_refs = app
        .get("/devoption/devoption.io.git/info/refs?service=git-receive-pack")
        .header("authorization", write_auth.as_str())
        .await;
    push_refs
        .assert_ok()
        .assert_header("content-type", "application/x-git-receive-pack-advertisement");
    assert!(push_refs.text().contains("# service=git-receive-pack"));

    let _ = git::delete_bare_repo(repo.storage_key).await;
    Ok(())
}

#[laravel::test]
async fn embedded_ssh_server_supports_real_git_clone_and_git_push(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().member().create().await?;
    let (key_dir, pub_key) = generate_temp_ssh_keypair().await?;
    let (host_key_dir, _) = generate_temp_ssh_keypair().await?;

    // Register the user's SSH public key.
    app.post("/settings/ssh-keys")
        .acting_as(&owner)
        .form([("title", "Test Key"), ("public_key", pub_key.trim())])
        .await
        .assert_redirect();

    // Create `/devoption` + repo `devoption/devoption.io`.
    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({ "name": "DevOption", "owner_id": owner.id }))
        .await
        .assert_redirect_to("/devoption");

    app.post("/devoption/-/projects")
        .acting_as(&owner)
        .json(json!({
            "name": "Platform",
            "slug": "platform",
            "create_initial_repo": true,
            "repo_name": "devoption.io",
            "repo_slug": "devoption.io",
            "repo_kind": "laravel_rust_app",
            "initialize_template": true,
        }))
        .await
        .assert_redirect_to("/devoption/-/projects/platform");

    let repo = Repository::find_by_full_path("devoption/devoption.io")
        .await?
        .expect("repo should exist");

    // Start the embedded russh server on an ephemeral loopback port.
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|err| laravel::Error::msg(err.to_string()))?;
    let port = listener
        .local_addr()
        .map_err(|err| laravel::Error::msg(err.to_string()))?
        .port();
    let host_key = git_ssh::ensure_host_key(&host_key_dir.join("id_ed25519")).await?;

    let server_task = laravel::task::spawn(async move {
        let _ = git_ssh::serve_on_listener(listener, host_key).await;
    });

    let work_dir = std::env::temp_dir().join(format!("devoption-ssh-clone-{}", str::uuid7()));
    let clone_dir = work_dir.join("devoption.io");
    fs::create_dir_all(&work_dir)
        .await
        .map_err(|err| laravel::Error::msg(err.to_string()))?;

    let priv_key_path = key_dir.join("id_ed25519");
    let ssh_cmd = format!(
        "ssh -i {} -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o IdentitiesOnly=yes -o BatchMode=yes",
        priv_key_path.display()
    );
    let clone_url = format!("ssh://git@127.0.0.1:{port}/devoption/devoption.io.git");

    // Real `git clone` over SSH!
    let clone_out = Command::new("git")
        .args(["clone", &clone_url, clone_dir.to_str().unwrap()])
        .env("GIT_SSH_COMMAND", &ssh_cmd)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .await
        .map_err(|err| laravel::Error::msg(err.to_string()))?;
    assert!(
        clone_out.status.success(),
        "git clone over SSH failed: {}",
        String::from_utf8_lossy(&clone_out.stderr)
    );
    assert!(clone_dir.join("Cargo.toml").exists());
    assert!(clone_dir.join("README.md").exists());

    // Commit a new file and run real `git push` over SSH!
    fs::write(clone_dir.join("CHANGELOG.md"), "# Changelog\n\n- Initial release\n")
        .await
        .map_err(|err| laravel::Error::msg(err.to_string()))?;

    for args in [
        vec!["config", "user.name", "Derek"],
        vec!["config", "user.email", "derek@devoption.io"],
        vec!["add", "CHANGELOG.md"],
        vec!["commit", "-m", "Add changelog"],
        vec!["push", "origin", "main"],
    ] {
        let out = Command::new("git")
            .current_dir(&clone_dir)
            .args(&args)
            .env("GIT_SSH_COMMAND", &ssh_cmd)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .await
            .map_err(|err| laravel::Error::msg(err.to_string()))?;
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // Newly pushed file is immediately browsable in the web UI!
    app.get("/devoption/devoption.io/-/blob/main/CHANGELOG.md")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/Show")
        .equals("blob.name", "CHANGELOG.md");

    server_task.abort();
    let _ = fs::remove_dir_all(work_dir).await;
    let _ = fs::remove_dir_all(key_dir).await;
    let _ = fs::remove_dir_all(host_key_dir).await;
    let _ = git::delete_bare_repo(repo.storage_key).await;

    Ok(())
}
