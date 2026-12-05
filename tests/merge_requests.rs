use std::path::Path;

use app::models::{MergeRequest, Repository, User};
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
async fn members_can_open_and_review_a_merge_request_without_changing_refs(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().member().create().await?;
    let member = User::factory().member().create().await?;
    let outsider = User::factory().member().create().await?;
    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({ "name": "Merge Example", "owner_id": owner.id }))
        .await
        .assert_redirect_to("/merge-example");
    app.post("/merge-example/-/members")
        .acting_as(&owner)
        .form([("email", member.email.as_str()), ("role", "member")])
        .await
        .assert_redirect();
    for slug in ["app", "other"] {
        app.post("/merge-example/-/projects")
            .acting_as(&owner)
            .json(json!({ "name": slug, "create_initial_repo": true, "repo_name": slug, "repo_slug": slug }))
            .await
            .assert_redirect();
    }

    const LIST: &str = "/merge-example/app/-/merge-requests";
    let repository = Repository::find_by_full_path("merge-example/app").await?.unwrap();
    let other = Repository::find_by_full_path("merge-example/other").await?.unwrap();
    let bare = git::bare_repo_path(repository.storage_key);
    let dir = std::env::temp_dir().join(laravel::str::uuid7().to_string());
    fs::create_dir(&dir).await?;
    git_in(&dir, &["clone", bare.to_str().unwrap(), "."]).await;
    git_in(&dir, &["config", "user.name", "Test Author"]).await;
    git_in(&dir, &["config", "user.email", "author@example.test"]).await;
    git_in(&dir, &["switch", "-c", "main"]).await;
    fs::write(dir.join("app.txt"), "original\n").await?;
    git_in(&dir, &["add", "."]).await;
    git_in(&dir, &["commit", "-m", "feat: add app"]).await;
    let base = git_in(&dir, &["rev-parse", "HEAD"]).await;
    git_in(&dir, &["branch", "already-in-main"]).await;
    git_in(&dir, &["switch", "-c", "feature/app"]).await;
    fs::write(dir.join("app.txt"), "proposed\n").await?;
    git_in(&dir, &["commit", "-am", "feat: change app"]).await;
    let source = git_in(&dir, &["rev-parse", "HEAD"]).await;
    git_in(&dir, &["switch", "main"]).await;
    fs::write(dir.join("target-only.txt"), "already on target\n").await?;
    git_in(&dir, &["add", "."]).await;
    git_in(&dir, &["commit", "-m", "docs: update target"]).await;
    let target = git_in(&dir, &["rev-parse", "HEAD"]).await;
    git_in(&dir, &["push", "origin", "main", "feature/app", "already-in-main"]).await;

    const BRANCHES: &str = "/merge-example/app/-/branches";
    let removal = |branch: &str, sha: &str| json!({ "branch": branch, "expected_sha": sha });
    let response = app.get(BRANCHES).acting_as(&member).await;
    let page = response.assert_ok().assert_inertia();
    page.component("repositories/Branches")
        .equals("repository.canManage", false);
    let inventory = page.prop("inventory.branches").unwrap().as_array().unwrap();
    assert!(
        inventory
            .iter()
            .any(|branch| branch["name"] == "main" && branch["protected"] == true)
    );
    assert!(
        inventory
            .iter()
            .any(|branch| branch["name"] == "already-in-main" && branch["merged"] == true)
    );
    assert!(
        inventory
            .iter()
            .any(|branch| branch["name"] == "feature/app" && branch["merged"] == false)
    );
    app.get(BRANCHES).acting_as(&outsider).await.assert_not_found();
    app.delete(BRANCHES)
        .acting_as(&member)
        .json(removal("already-in-main", &base))
        .await
        .assert_forbidden();
    for (branch, sha) in [
        ("main", &target),
        ("already-in-main", &source),
        ("feature/app", &source),
    ] {
        app.delete(BRANCHES)
            .acting_as(&owner)
            .json(removal(branch, sha))
            .await
            .assert_unprocessable()
            .assert_invalid(&["expected_sha"]);
    }
    git_in(&bare, &["symbolic-ref", "HEAD", "refs/heads/already-in-main"]).await;
    app.delete(BRANCHES)
        .acting_as(&owner)
        .json(removal("already-in-main", &base))
        .await
        .assert_unprocessable()
        .assert_invalid(&["expected_sha"]);
    git_in(&bare, &["symbolic-ref", "HEAD", "refs/heads/main"]).await;
    app.delete(BRANCHES)
        .acting_as(&owner)
        .json(removal("already-in-main", &base))
        .await
        .assert_redirect_to(BRANCHES);
    assert!(
        !git_in(&bare, &["for-each-ref", "--format=%(refname)", "refs/heads"])
            .await
            .contains("already-in-main")
    );
    git_in(&dir, &["push", "origin", "feature/app:refs/heads/abandoned"]).await;
    app.delete(BRANCHES)
        .acting_as(&owner)
        .json(json!({
            "branch": "abandoned", "expected_sha": &source, "confirm_unmerged": true,
        }))
        .await
        .assert_redirect_to(BRANCHES);
    assert!(
        !git_in(&bare, &["for-each-ref", "--format=%(refname)", "refs/heads"])
            .await
            .contains("abandoned")
    );

    let form = |source: &str, target: &str| {
        json!({
            "source_branch": source, "target_branch": target, "title": "Change the app", "description": "Review this change.",
        })
    };
    app.get(LIST).await.assert_redirect_to("/login");
    app.get(LIST).acting_as(&outsider).await.assert_not_found();
    app.post(LIST)
        .acting_as(&outsider)
        .json(form("feature/app", "main"))
        .await
        .assert_not_found();
    app.get(format!("{LIST}/new?source=feature%2Fapp"))
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/NewMergeRequest")
        .equals("preferredSource", "feature/app");
    for (source, target, invalid) in [
        ("main", "main", "source_branch"),
        ("not-pushed", "main", "source_branch"),
        ("feature/app", "not-pushed", "target_branch"),
        ("already-in-main", "main", "source_branch"),
    ] {
        app.post(LIST)
            .acting_as(&member)
            .json(form(source, target))
            .await
            .assert_unprocessable()
            .assert_invalid(&[invalid]);
    }

    let created = app
        .post(LIST)
        .acting_as(&member)
        .json(form("feature/app", "main"))
        .await;
    let request = MergeRequest::first_where(MergeRequest::repository_id.eq(repository.id))
        .await?
        .unwrap();
    let url = format!("{LIST}/{}", request.id);
    let cleanup = format!("{url}/source-branch");
    app.delete(&cleanup)
        .acting_as(&owner)
        .json(json!({ "expected_sha": &source }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["expected_sha"]);
    created.assert_redirect_to(&url);
    assert_eq!(request.author_id, Some(member.id));
    assert_eq!(git_in(&bare, &["rev-parse", "refs/heads/main"]).await, target);
    assert_eq!(git_in(&bare, &["rev-parse", "refs/heads/feature/app"]).await, source);

    app.post(LIST)
        .acting_as(&owner)
        .json(form("feature/app", "main"))
        .await
        .assert_unprocessable()
        .assert_invalid(&["source_branch"]);
    app.get(LIST)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/MergeRequests")
        .equals("requests.0.title", "Change the app")
        .equals("requests.0.status", "open")
        .equals("canOpen", true);
    app.get(&url).acting_as(&outsider).await.assert_not_found();
    app.get(format!("/merge-example/other/-/merge-requests/{}", request.id))
        .acting_as(&owner)
        .await
        .assert_not_found();

    let response = app.get(&url).acting_as(&owner).await;
    let page = response.assert_ok().assert_inertia();
    page.component("repositories/MergeRequest")
        .equals("description", "Review this change.")
        .equals("changes.commits.baseSha", &base)
        .equals("changes.commits.sourceSha", &source)
        .equals("changes.commits.targetSha", &target);
    let patch = page.prop("changes.preview.patch").unwrap().as_str().unwrap();
    assert!(patch.contains("-original\n+proposed"));
    assert!(!patch.contains("target-only.txt"));

    git_in(&dir, &["switch", "feature/app"]).await;
    fs::write(dir.join("app.txt"), "updated proposal\n").await?;
    git_in(&dir, &["commit", "-am", "fix: update the proposal"]).await;
    let updated = git_in(&dir, &["rev-parse", "HEAD"]).await;
    git_in(&dir, &["push", "origin", "feature/app"]).await;
    app.get(&url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("changes.commits.sourceSha", &updated);
    git_in(&dir, &["switch", "main"]).await;
    git_in(&dir, &["merge", "--no-ff", "-m", "feat: merge proposal", "feature/app"]).await;
    let merged = git_in(&dir, &["rev-parse", "HEAD"]).await;
    git_in(&dir, &["push", "origin", "main"]).await;
    app.get(&url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("cleanupSha", &updated);
    app.get(&url)
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("cleanupSha", json!(null));
    app.delete(&cleanup)
        .acting_as(&member)
        .json(json!({ "expected_sha": &updated }))
        .await
        .assert_forbidden();
    app.delete(&cleanup)
        .acting_as(&owner)
        .json(json!({ "expected_sha": &source }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["expected_sha"]);
    app.delete(&cleanup)
        .acting_as(&owner)
        .json(json!({ "expected_sha": &updated }))
        .await
        .assert_redirect_to(&url);
    app.get(&url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("mergeRequest.status", "merged")
        .equals("unavailable", "The merged source branch was deleted.");
    assert_eq!(git_in(&bare, &["rev-parse", "refs/heads/main"]).await, merged);
    assert!(
        !git_in(&bare, &["for-each-ref", "--format=%(refname)", "refs/heads"])
            .await
            .contains("feature/app")
    );

    fs::remove_dir_all(dir).await?;
    git::delete_bare_repo(repository.storage_key).await?;
    git::delete_bare_repo(other.storage_key).await?;
    Ok(())
}
