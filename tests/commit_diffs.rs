use std::path::Path;

use app::models::{Repository, User};
use app::support::git;
use laravel::testing::prelude::*;
use tokio::{fs, process::Command};

async fn git_in(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(dir)
        .args(["-c", "core.hooksPath=/dev/null", "-c", "commit.gpgSign=false"])
        .args(args)
        .output()
        .await
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim_end().into()
}

#[laravel::test]
async fn repository_readers_can_view_the_patch_for_a_commit(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().member().create().await?;
    let reader = User::factory().member().create().await?;
    let outsider = User::factory().member().create().await?;
    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({ "name": "Diff Example", "owner_id": owner.id }))
        .await
        .assert_redirect_to("/diff-example");
    app.post("/diff-example/-/members")
        .acting_as(&owner)
        .form([("email", reader.email.as_str()), ("role", "member")])
        .await
        .assert_redirect();
    app.post("/diff-example/-/projects")
        .acting_as(&owner)
        .json(json!({
            "name": "Example", "create_initial_repo": true, "repo_name": "Example", "repo_slug": "example",
        }))
        .await
        .assert_redirect();
    let repository = Repository::find_by_full_path("diff-example/example").await?.unwrap();
    let bare = git::bare_repo_path(repository.storage_key);
    let dir = std::env::temp_dir().join(laravel::str::uuid7().to_string());
    fs::create_dir(&dir).await?;
    git_in(&dir, &["clone", bare.to_str().unwrap(), "."]).await;
    git_in(&dir, &["config", "user.name", "Example Author"]).await;
    git_in(&dir, &["config", "user.email", "author@example.test"]).await;
    git_in(&dir, &["switch", "-c", "main"]).await;

    fs::write(dir.join("example.txt"), "original line\n").await?;
    git_in(&dir, &["add", "."]).await;
    git_in(&dir, &["commit", "-m", "feat: add example"]).await;
    let root = git_in(&dir, &["rev-parse", "HEAD"]).await;

    git_in(&dir, &["switch", "-c", "feature/example"]).await;
    fs::write(dir.join("example.txt"), "updated line\n").await?;
    fs::write(dir.join("asset.dat"), b"\0binary").await?;
    git_in(&dir, &["add", "."]).await;
    git_in(&dir, &["commit", "-m", "feat: update example"]).await;
    let feature = git_in(&dir, &["rev-parse", "HEAD"]).await;

    git_in(&dir, &["switch", "main"]).await;
    fs::write(dir.join("notes.txt"), "already on main\n").await?;
    git_in(&dir, &["add", "notes.txt"]).await;
    git_in(&dir, &["commit", "-m", "docs: add notes"]).await;
    let first_parent = git_in(&dir, &["rev-parse", "HEAD"]).await;
    git_in(&dir, &["merge", "--no-ff", "-m", "Merge example", "feature/example"]).await;
    let merge = git_in(&dir, &["rev-parse", "HEAD"]).await;

    git_in(&dir, &["commit", "--allow-empty", "-m", "chore: empty commit"]).await;
    let empty = git_in(&dir, &["rev-parse", "HEAD"]).await;
    fs::write(dir.join("large.txt"), "example\n".repeat(7_000)).await?;
    git_in(&dir, &["add", "large.txt"]).await;
    git_in(&dir, &["commit", "-m", "test: add a large patch"]).await;
    let large = git_in(&dir, &["rev-parse", "HEAD"]).await;
    fs::write(dir.join("one-line.txt"), "x".repeat(300_000)).await?;
    git_in(&dir, &["add", "one-line.txt"]).await;
    git_in(&dir, &["commit", "-m", "test: add a long line"]).await;
    let long_line = git_in(&dir, &["rev-parse", "HEAD"]).await;
    git_in(&dir, &["push", "origin", "main", "feature/example"]).await;

    let base = "/diff-example/example/-";
    let url = |sha: &str| format!("{base}/commit/{sha}");
    app.get(url(&feature)).await.assert_redirect_to("/login");
    app.get(url(&feature)).acting_as(&outsider).await.assert_not_found();
    app.get(url("main")).acting_as(&reader).await.assert_not_found();
    app.get(url(&"f".repeat(40)))
        .acting_as(&reader)
        .await
        .assert_not_found();

    app.get(format!("{base}/commits/feature/example"))
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/Commits")
        .equals("commits.0.sha", &feature);
    let response = app.get(url(&root)).acting_as(&reader).await;
    let detail = response.assert_ok().assert_inertia();
    detail
        .component("repositories/Commit")
        .equals("commit.parents", json!([]));
    assert!(
        detail
            .prop("commit.patch")
            .unwrap()
            .as_str()
            .unwrap()
            .contains("+original line")
    );

    let response = app.get(url(&feature)).acting_as(&reader).await;
    let detail = response.assert_ok().assert_inertia();
    detail
        .equals("commit.subject", "feat: update example")
        .equals("commit.parents", json!([root]));
    let patch = detail.prop("commit.patch").unwrap().as_str().unwrap();
    assert!(patch.contains("-original line\n+updated line"));
    assert!(patch.contains("Binary files"));

    let response = app.get(url(&merge)).acting_as(&reader).await;
    let detail = response.assert_ok().assert_inertia();
    detail.equals("commit.parents", json!([first_parent, feature]));
    let patch = detail.prop("commit.patch").unwrap().as_str().unwrap();
    assert!(patch.contains("+updated line"));
    assert!(!patch.contains("notes.txt"));

    app.get(url(&empty))
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("commit.patch", "");
    let response = app.get(url(&large)).acting_as(&reader).await;
    let detail = response.assert_ok().assert_inertia();
    detail.equals("commit.truncated", true);
    assert_eq!(
        detail.prop("commit.patch").unwrap().as_str().unwrap().lines().count(),
        6_000
    );

    let response = app.get(url(&long_line)).acting_as(&reader).await;
    let detail = response.assert_ok().assert_inertia();
    detail.equals("commit.truncated", true);
    assert_eq!(detail.prop("commit.patch").unwrap().as_str().unwrap().len(), 256 * 1024);

    git_in(&dir, &["commit", "--allow-empty", "-m", "chore: unlisted commit"]).await;
    let unlisted = git_in(&dir, &["rev-parse", "HEAD"]).await;
    git_in(&dir, &["push", "origin", "HEAD:refs/heads/transient"]).await;
    git_in(&dir, &["push", "origin", ":refs/heads/transient"]).await;
    app.get(url(&unlisted)).acting_as(&reader).await.assert_not_found();

    fs::remove_dir_all(dir).await?;
    git::delete_bare_repo(repository.storage_key).await?;
    Ok(())
}
