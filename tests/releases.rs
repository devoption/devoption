use std::path::Path;

use app::models::{Repository, RepositoryRelease, User};
use app::support::git;
use laravel::testing::prelude::*;
use tokio::process::Command;

const REPO: &str = "/release-example/sample";
const TAGS: &str = "/release-example/sample/-/tags";
const RELEASES: &str = "/release-example/sample/-/releases";

async fn git_at(path: &Path, args: &[&str]) -> String {
    let output = Command::new("git").current_dir(path).args(args).output().await.unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim_end().to_owned()
}

#[laravel::test]
async fn releases_pin_tags_and_versioned_docs_using_repository_permissions(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().member().create().await?;
    let reader = User::factory().member().create().await?;
    let outsider = User::factory().member().create().await?;

    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({ "name": "Release Example", "owner_id": owner.id }))
        .await
        .assert_redirect_to("/release-example");
    app.post("/release-example/-/members")
        .acting_as(&owner)
        .form([("email", reader.email.as_str()), ("role", "member")])
        .await
        .assert_redirect();
    app.post("/release-example/-/projects")
        .acting_as(&owner)
        .json(json!({
            "name": "Release Example",
            "slug": "release-example",
            "create_initial_repo": true,
            "repo_name": "Sample",
            "repo_slug": "sample",
            "repo_kind": "laravel_rust_app",
            "initialize_template": true,
        }))
        .await
        .assert_redirect_to("/release-example/-/projects/release-example");
    let repository = Repository::find_by_full_path(REPO.trim_start_matches('/'))
        .await?
        .unwrap();
    let bare = git::bare_repo_path(repository.storage_key);
    let clone = std::env::temp_dir().join(format!("release-test-{}", repository.storage_key));
    let bare_path = bare.to_str().unwrap();
    git_at(&std::env::temp_dir(), &["clone", bare_path, clone.to_str().unwrap()]).await;
    git_at(&clone, &["config", "user.name", "Release Test"]).await;
    git_at(&clone, &["config", "user.email", "release-test@example.test"]).await;
    tokio::fs::create_dir_all(clone.join("docs/guides")).await?;
    tokio::fs::write(clone.join("docs/README.md"), "# Published guide\n").await?;
    tokio::fs::write(clone.join("docs/guides/setup.txt"), "Setup in v1\n").await?;
    tokio::fs::write(clone.join("docs/logo.png"), b"not documentation").await?;
    git_at(&clone, &["add", "docs"]).await;
    git_at(&clone, &["commit", "-m", "Add original versioned docs"]).await;
    git_at(&clone, &["push", "origin", "main"]).await;
    let commit = git_at(&clone, &["rev-parse", "HEAD"]).await;

    app.get(TAGS)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/Tags")
        .equals("branches.0.commitSha", &commit);
    app.get(TAGS)
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("branches", json!([]));
    app.get(RELEASES).acting_as(&outsider).await.assert_not_found();

    let create = json!({ "tag_name": "v1.0.0", "branch": "main", "commit_sha": commit });
    app.post(TAGS)
        .acting_as(&reader)
        .json(create.clone())
        .await
        .assert_forbidden();
    app.post(TAGS)
        .acting_as(&owner)
        .json(create.clone())
        .await
        .assert_redirect_to(TAGS);
    app.post(TAGS)
        .acting_as(&owner)
        .json(create)
        .await
        .assert_unprocessable()
        .assert_invalid(&["tag_name"]);
    app.get(TAGS)
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("tags.0.name", "v1.0.0")
        .equals("tags.0.commitSha", &commit);
    app.get(format!("{RELEASES}?tag=v1.0.0"))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/Releases")
        .equals("selectedTag", "v1.0.0");

    let publish = json!({
        "tag_name": "v1.0.0",
        "tag_object_sha": commit,
        "commit_sha": commit,
        "title": "First release",
        "notes": "The **first** release.",
        "docs_path": "docs/",
    });
    app.post(RELEASES)
        .acting_as(&reader)
        .json(publish.clone())
        .await
        .assert_forbidden();
    let mut invalid_docs = publish.clone();
    invalid_docs["docs_path"] = json!("../docs");
    app.post(RELEASES)
        .acting_as(&owner)
        .json(invalid_docs)
        .await
        .assert_unprocessable()
        .assert_invalid(&["docs_path"]);
    let mut invalid_commit = publish.clone();
    invalid_commit["commit_sha"] = json!("0".repeat(40));
    app.post(RELEASES)
        .acting_as(&owner)
        .json(invalid_commit)
        .await
        .assert_unprocessable()
        .assert_invalid(&["tag_name"]);
    app.post(RELEASES)
        .acting_as(&owner)
        .json(publish.clone())
        .await
        .assert_redirect();
    let release = RepositoryRelease::first_where(
        RepositoryRelease::repository_id.eq(repository.id) & RepositoryRelease::tag_name.eq("v1.0.0"),
    )
    .await?
    .unwrap();
    let detail = format!("{RELEASES}/{}", release.id);
    assert_eq!(release.commit_sha, commit);
    assert_eq!(release.tag_object_sha, commit);
    assert_eq!(release.created_by, Some(owner.id));
    app.post(RELEASES)
        .acting_as(&owner)
        .json(publish)
        .await
        .assert_unprocessable()
        .assert_invalid(&["tag_name"]);

    tokio::fs::write(clone.join("docs/README.md"), "# New docs\n").await?;
    git_at(&clone, &["commit", "-am", "Change documentation on main"]).await;
    git_at(&clone, &["push", "origin", "main"]).await;
    let next_commit = git_at(&clone, &["rev-parse", "HEAD"]).await;
    git_at(&bare, &["update-ref", "refs/tags/v1.0.0", &next_commit, &commit]).await;

    app.post(TAGS)
        .acting_as(&owner)
        .json(json!({ "tag_name": "stale", "branch": "main", "commit_sha": commit }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["branch"]);
    app.get(TAGS)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("tags.0.movedSinceRelease", true)
        .equals("tags.0.commitSha", &next_commit);
    app.get(&detail)
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/Release")
        .equals("release.commitSha", &commit)
        .equals("release.notes", "The **first** release.")
        .equals(
            "release.documentation.files",
            json!(["docs/README.md", "docs/guides/setup.txt"]),
        )
        .equals("release.documentation.selected.content", "# Published guide\n");
    app.get(format!("{detail}?doc=docs%2Fguides%2Fsetup.txt"))
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("release.documentation.selected.content", "Setup in v1\n");
    app.get(format!("{detail}?doc=..%2FREADME.md"))
        .acting_as(&reader)
        .await
        .assert_not_found();
    app.get(&detail).acting_as(&outsider).await.assert_not_found();

    git_at(&clone, &["tag", "-a", "v1.1.0", "-m", "Annotated release"]).await;
    git_at(&clone, &["push", "origin", "refs/tags/v1.1.0"]).await;
    let annotated = git_at(&clone, &["rev-parse", "refs/tags/v1.1.0"]).await;
    assert_ne!(annotated, next_commit);
    app.get(format!("{RELEASES}?tag=v1.1.0"))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("availableTags.0.objectSha", &annotated)
        .equals("availableTags.0.commitSha", &next_commit);
    app.post(RELEASES)
        .acting_as(&owner)
        .json(json!({
            "tag_name": "v1.1.0", "tag_object_sha": annotated, "commit_sha": next_commit,
            "title": "", "notes": "", "docs_path": "",
        }))
        .await
        .assert_redirect();
    let annotated_release = RepositoryRelease::first_where(
        RepositoryRelease::repository_id.eq(repository.id) & RepositoryRelease::tag_name.eq("v1.1.0"),
    )
    .await?
    .unwrap();
    assert_eq!(annotated_release.title, "v1.1.0");
    assert_eq!(annotated_release.tag_object_sha, annotated);
    assert_eq!(annotated_release.commit_sha, next_commit);
    assert!(annotated_release.documentation.is_none());
    assert!(annotated_release.notes.is_none());

    tokio::fs::remove_dir_all(clone).await?;
    git::delete_bare_repo(repository.storage_key).await?;
    Ok(())
}
