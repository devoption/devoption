use app::models::{
    Organization, PersonalAccessToken, PipelineRun, Project, Repository, RepositoryKind, RepositoryRelease, TokenScope,
    User,
};
use app::support::{cargo_registry, pipelines};
use laravel::model::create;
use laravel::testing::prelude::*;
use tokio::{fs, net::TcpListener, process::Command};

async fn run(command: &mut Command) {
    let result = command.output().await.unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[tokio::test]
async fn cargo_fetches_exact_released_bytes_from_a_clean_cache() -> laravel::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let origin = format!("http://{}", listener.local_addr()?);
    let app = app::testing::configure().with_env("APP_URL", &origin).create();
    let dir = std::env::temp_dir().join(laravel::str::uuid7().to_string());
    let library = dir.join("library");
    fs::create_dir_all(library.join("src")).await?;
    const NAME: &str = "lab-registry-fixture";
    const VERSION: &str = "2.3.4";
    fs::write(
        library.join("Cargo.toml"),
        format!("[package]\nname = \"{NAME}\"\nversion = \"{VERSION}\"\nedition = \"2024\"\n"),
    )
    .await?;
    fs::write(library.join("src/lib.rs"), "pub fn answer() -> u8 { 42 }\n").await?;
    let target = dir.join("package-target");
    run(Command::new("cargo")
        .current_dir(&library)
        .args(["package", "--offline", "--allow-dirty", "--target-dir"])
        .arg(&target))
    .await;
    let crate_file = target.join(format!("package/{NAME}-{VERSION}.crate"));
    let original = fs::read(&crate_file).await?;

    let (organization_id, token, git_token, outsider_token, storage, digest) = app
        .scope(async || {
            let admin = User::factory().admin().create().await?;
            let outsider = User::factory().member().create().await?;
            let organization = Organization::factory().create().await?;
            let project = create!(Project {
                organization_id: organization.id,
                name: "Registry fixture",
                slug: "registry-fixture"
            })
            .await?;
            let repository = create!(Repository {
                organization_id: organization.id,
                project_id: project.id,
                name: "library",
                slug: "library",
                full_path: format!("{}/library", organization.full_path),
                default_branch: "main",
                kind: RepositoryKind::LaravelRustLibrary,
                storage_key: laravel::str::uuid7(),
            })
            .await?;
            let root = pipelines::root();
            let blob = pipelines::registry::store(&root, &crate_file, "package", "library.crate").await?;
            let digest = blob.digest.clone();
            let sha = "a".repeat(40);
            let run = create!(PipelineRun {
                repository_id: repository.id,
                branch: "test-release",
                commit_sha: &sha,
                tree_sha: &sha,
                kind: "laravel_rust_library",
                image: format!("sha256:{}", "0".repeat(64)),
                status: "passed",
                timeout_seconds: 60,
                template_revision: 1,
            })
            .await?;
            pipelines::registry::register(&run, vec![blob]).await?;
            let artifact = app::models::PipelineArtifact::first_where(app::models::PipelineArtifact::run_id.eq(run.id))
                .await?
                .unwrap();
            let release = create!(RepositoryRelease {
                repository_id: repository.id,
                tag_name: "v2.3.4",
                tag_object_sha: &sha,
                commit_sha: &sha,
                title: "Fixture release",
                created_by: Some(admin.id),
            })
            .await?;
            let entry = cargo_registry::read_index_entry(
                pipelines::registry::blob_path(&root, &digest)?,
                digest.clone(),
                cargo_registry::index_url(&origin, organization.id),
            )
            .await?;
            let package = cargo_registry::claim_package(&repository, &entry).await?.unwrap();
            let other_repo = create!(Repository {
                organization_id: organization.id,
                project_id: project.id,
                name: "other",
                slug: "other",
                full_path: format!("{}/other", organization.full_path),
                default_branch: "main",
                kind: RepositoryKind::LaravelRustLibrary,
                storage_key: laravel::str::uuid7(),
            })
            .await?;
            assert!(cargo_registry::claim_package(&other_repo, &entry).await?.is_none());
            cargo_registry::publish(&package, release.id, &artifact, &entry).await?;
            assert!(
                cargo_registry::publish(&package, release.id, &artifact, &entry)
                    .await
                    .is_err()
            );
            let (_, token) = PersonalAccessToken::issue(&admin, "fixture", vec![TokenScope::CargoRead], None).await?;
            let (_, git_token) =
                PersonalAccessToken::issue(&admin, "git fixture", vec![TokenScope::GitRead], None).await?;
            let (_, outsider_token) =
                PersonalAccessToken::issue(&outsider, "other fixture", vec![TokenScope::CargoRead], None).await?;
            Ok::<_, laravel::Error>((organization.id, token, git_token, outsider_token, root, digest))
        })
        .await?;

    let base = format!("/api/cargo/{organization_id}");
    let index_file = format!("{base}/index/{}", cargo_registry::index_path(NAME));
    let download = format!("{base}/download/{NAME}/{VERSION}");
    app.get(format!("{base}/index/config.json")).await.assert_status(401);
    app.get(&index_file)
        .header("Authorization", &git_token)
        .await
        .assert_forbidden();
    app.get(&index_file)
        .header("Authorization", &outsider_token)
        .await
        .assert_not_found();
    app.get(&download)
        .header("Authorization", &outsider_token)
        .await
        .assert_not_found();
    app.get(&index_file)
        .header("Authorization", &token)
        .await
        .assert_ok()
        .assert_see(&digest);

    let service = tokio::spawn(async move { axum::serve(listener, app.into_router()).await });
    let consumer = dir.join("consumer");
    fs::create_dir_all(consumer.join("src")).await?;
    fs::create_dir(consumer.join(".cargo")).await?;
    fs::write(
        consumer.join("Cargo.toml"),
        "[package]\nname = \"consumer\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .await?;
    fs::write(
        consumer.join("src/main.rs"),
        "fn main() { assert_eq!(lab_registry_fixture::answer(), 42); }",
    )
    .await?;
    fs::write(
        consumer.join(".cargo/config.toml"),
        format!(
            "[registries.devoption]\nindex = \"{}\"\ncredential-provider = \"cargo:token\"\n",
            cargo_registry::index_url(&origin, organization_id),
        ),
    )
    .await?;
    let cargo_home = dir.join("fresh-cargo");
    let make_cargo = || {
        let mut command = Command::new("cargo");
        command
            .current_dir(&consumer)
            .env("CARGO_HOME", &cargo_home)
            .env("CARGO_NET_OFFLINE", "false")
            .env("CARGO_TARGET_DIR", dir.join("consumer-target"))
            .env("CARGO_REGISTRIES_DEVOPTION_TOKEN", &token);
        command
    };
    run(make_cargo().args(["add", &format!("{NAME}@={VERSION}"), "--registry", "devoption"])).await;
    run(make_cargo().args(["run", "--locked"])).await;
    let lock = fs::read_to_string(consumer.join("Cargo.lock")).await?;
    assert!(lock.contains(&format!("checksum = \"{digest}\"")));
    let mut caches = fs::read_dir(cargo_home.join("registry/cache")).await?;
    let cache = caches.next_entry().await?.unwrap().path();
    assert_eq!(fs::read(cache.join(format!("{NAME}-{VERSION}.crate"))).await?, original);
    service.abort();
    fs::remove_dir_all(dir).await?;
    fs::remove_dir_all(storage).await?;
    Ok(())
}
