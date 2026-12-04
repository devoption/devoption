use app::models::{Organization, Project, Repository, RepositoryKind, User};
use app::support::git;
use laravel::testing::prelude::*;

#[laravel::test]
async fn projects_host_multiple_typed_git_repositories_with_live_browsing_and_cleanup(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().member().create().await?;
    let member = User::factory().member().create().await?;
    let outsider = User::factory().member().create().await?;

    // Admin creates `/devoption` owned by `owner`.
    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({ "name": "DevOption", "owner_id": owner.id }))
        .await
        .assert_redirect_to("/devoption");

    // Owner adds `member` as regular Member.
    app.post("/devoption/-/members")
        .acting_as(&owner)
        .form([("email", member.email.as_str()), ("role", "member")])
        .await
        .assert_redirect();

    // Regular member cannot create a project.
    app.get("/devoption/-/projects/new")
        .acting_as(&member)
        .await
        .assert_forbidden();

    // Owner creates a project with an initial Laravel Rust App repo (`devoption/devoption.io`).
    app.post("/devoption/-/projects")
        .acting_as(&owner)
        .json(json!({
            "name": "DevOption Platform",
            "slug": "platform",
            "description": "Core web platform and shared crates",
            "create_initial_repo": true,
            "repo_name": "devoption.io",
            "repo_slug": "devoption.io",
            "repo_kind": "laravel_rust_app",
            "initialize_template": true,
        }))
        .await
        .assert_redirect_to("/devoption/-/projects/platform");

    let app_repo = Repository::find_by_full_path("devoption/devoption.io")
        .await?
        .expect("app repository should exist");
    assert_eq!(app_repo.kind, RepositoryKind::LaravelRustApp);
    assert!(git::bare_repo_path(app_repo.storage_key).exists());

    // Owner adds a second repository (Cargo library crate) to the SAME project!
    app.get("/devoption/-/projects/platform/repositories/new")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/Create");

    app.post("/devoption/-/projects/platform/repositories")
        .acting_as(&owner)
        .json(json!({
            "name": "laravel-billing",
            "slug": "laravel-billing",
            "kind": "laravel_rust_library",
            "default_branch": "main",
            "initialize_template": true,
        }))
        .await
        .assert_redirect_to("/devoption/laravel-billing");

    let lib_repo = Repository::find_by_full_path("devoption/laravel-billing")
        .await?
        .expect("library repository should exist");
    assert_eq!(lib_repo.kind, RepositoryKind::LaravelRustLibrary);
    assert!(git::bare_repo_path(lib_repo.storage_key).exists());

    // Project page lists both repositories.
    app.get("/devoption/-/projects/platform")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("projects/Show")
        .equals("project.repositoriesCount", 2);

    // Sub-org cannot collide with an existing repository path.
    app.post("/devoption/-/organizations")
        .acting_as(&owner)
        .json(json!({ "name": "Collision", "slug": "devoption.io" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["slug"]);

    // Regular member can browse code, subdirectories, blobs, and commits, while outsider gets 404.
    app.get("/devoption/devoption.io")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/Show")
        .equals("isEmpty", false)
        .equals("currentRef", "main")
        .equals("repository.kind", "laravel_rust_app");

    app.get("/devoption/devoption.io/-/tree/main/src")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/Show")
        .equals("currentPath", "src");

    app.get("/devoption/laravel-billing/-/blob/main/Cargo.toml")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/Show")
        .equals("blob.name", "Cargo.toml");

    app.get("/devoption/devoption.io/-/commits/main")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/Commits");

    app.get("/devoption/devoption.io")
        .acting_as(&outsider)
        .await
        .assert_not_found();

    app.get("/devoption/devoption.io/-/settings")
        .acting_as(&member)
        .await
        .assert_forbidden();

    // Platform admin can inspect & manage in support mode.
    app.get("/devoption/devoption.io")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("repositories/Show")
        .equals("repository.isSupportView", true);

    // Renaming the parent org cascades `full_path` to its repositories.
    app.patch("/devoption/-/settings")
        .acting_as(&owner)
        .form([("name", "DevOption HQ"), ("slug", "devoption-hq")])
        .await
        .assert_redirect_to("/devoption-hq/-/settings");

    let moved_repo = Repository::find_by_full_path("devoption-hq/devoption.io")
        .await?
        .expect("repository full_path should cascade on organization rename");
    assert_eq!(moved_repo.id, app_repo.id);

    // Deleting a single repository removes its bare git directory on disk.
    let lib_key = lib_repo.storage_key;
    app.delete("/devoption-hq/laravel-billing/-/settings")
        .acting_as(&owner)
        .form([("confirmation", "devoption-hq/laravel-billing")])
        .await
        .assert_redirect_to("/devoption-hq/-/projects/platform");

    assert!(!git::bare_repo_path(lib_key).exists());

    // Deleting the project cleans up the remaining repository on disk.
    let app_key = app_repo.storage_key;
    let org = Organization::find_by_full_path("devoption-hq")
        .await?
        .expect("org should exist");
    let project = Project::find_in_organization(&org, "platform")
        .await?
        .expect("project should exist");

    app.delete("/devoption-hq/-/projects/platform/settings")
        .acting_as(&owner)
        .form([("confirmation", "platform")])
        .await
        .assert_redirect_to("/devoption-hq");

    app.assert_model_missing(&project).await;
    assert!(!git::bare_repo_path(app_key).exists());

    Ok(())
}
