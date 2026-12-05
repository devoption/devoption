use std::path::Path;

use app::models::{
    PipelineArtifact, PipelinePromotion, PipelineReleaseCursor, PipelineRun, PipelineTemplate, Repository,
    RepositoryRelease, User,
};
use app::support::{git, git_releases, pipelines};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use tokio::{fs, process::Command};

async fn exec(dir: &Path, tool: &str, args: &[&str]) -> String {
    let output = Command::new(tool).current_dir(dir).args(args).output().await.unwrap();
    assert!(
        output.status.success(),
        "{tool} {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim_end().to_owned()
}

async fn signed_fixture(root: &Path, run: &PipelineRun, fixture_key: &Path) -> laravel::Result<String> {
    let dir = root.join(format!("fixture-{}", run.id));
    fs::create_dir(&dir).await?;
    let mut blobs = Vec::new();
    let library = if run.kind == "laravel_rust_library" {
        let package_dir = dir.join("library");
        fs::create_dir_all(package_dir.join("src")).await?;
        fs::write(
            package_dir.join("Cargo.toml"),
            "[package]\nname = \"sample-lib\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        )
        .await?;
        fs::write(package_dir.join("src/lib.rs"), "pub fn value() -> u8 { 42 }").await?;
        let target = package_dir.join("target");
        exec(
            &package_dir,
            "cargo",
            &[
                "package",
                "--offline",
                "--allow-dirty",
                "--target-dir",
                target.to_str().unwrap(),
            ],
        )
        .await;
        Some(target.join("package/sample-lib-0.1.0.crate"))
    } else {
        None
    };
    for (role, file) in pipelines::registry::required_outputs(&run.kind) {
        if let Some(package) = library.as_ref().filter(|_| role == "package") {
            fs::copy(package, dir.join(file)).await?;
        } else if let Some(architecture) = pipelines::registry::package_architecture(role) {
            let machine = if architecture == app::models::NodeArchitecture::Aarch64 {
                183
            } else {
                62
            };
            let mut bytes = [0u8; 20];
            bytes[..6].copy_from_slice(b"\x7fELF\x02\x01");
            bytes[18] = machine;
            let gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            let mut tar = tar::Builder::new(gzip);
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tar.append_data(&mut header, "./bin/app", bytes.as_slice())?;
            fs::write(dir.join(file), tar.into_inner()?.finish()?).await?;
        } else {
            fs::write(dir.join(file), format!("test fixture {role} for {}", run.kind)).await?;
        }
        blobs.push(pipelines::registry::store(root, &dir.join(file), role, file).await?);
    }
    let digest = blobs
        .iter()
        .find(|blob| pipelines::registry::is_package(&blob.role))
        .unwrap()
        .digest
        .clone();
    fs::write(
        dir.join("provenance.json"),
        serde_json::to_vec(&json!({
            "repository_id": run.repository_id, "run_id": run.id, "tree": run.tree_sha,
            "commit": run.commit_sha, "template_revision": run.template_revision, "image": run.image,
            "outputs": blobs,
        }))?,
    )
    .await?;
    exec(
        &dir,
        "openssl",
        &[
            "pkey",
            "-in",
            fixture_key.to_str().unwrap(),
            "-pubout",
            "-out",
            "signer.pem",
        ],
    )
    .await;
    exec(
        &dir,
        "openssl",
        &[
            "dgst",
            "-sha256",
            "-sign",
            fixture_key.to_str().unwrap(),
            "-out",
            "provenance.sig",
            "provenance.json",
        ],
    )
    .await;
    for (role, file) in pipelines::registry::SIGNED_OUTPUTS {
        blobs.push(pipelines::registry::store(root, &dir.join(file), role, file).await?);
    }
    pipelines::registry::register(run, blobs).await?;
    update!(PipelineRun::query().filter(PipelineRun::id.eq(run.id)) { status: "passed" }).await?;
    Ok(digest)
}

#[laravel::test]
async fn typed_pipelines_preserve_signed_bytes_and_block_untested_or_tampered_promotions(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().member().create().await?;
    let outsider = User::factory().member().create().await?;
    const ADMIN: &str = "/admin/pipelines";
    app.get(ADMIN).acting_as(&owner).await.assert_forbidden();
    app.get(ADMIN)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Pipelines")
        .equals("templates.0.enabled", false)
        .equals("templates.1.enabled", false);
    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({ "name": "Pipeline Example", "owner_id": owner.id }))
        .await
        .assert_redirect_to("/pipeline-example");
    let root = std::env::temp_dir().join(format!("pipeline-test-{}", laravel::str::uuid7()));
    fs::create_dir(&root).await?;
    let fixture_key = root.join("fixture-test-signing.pem");
    exec(
        &root,
        "openssl",
        &[
            "genpkey",
            "-algorithm",
            "EC",
            "-pkeyopt",
            "ec_paramgen_curve:prime256v1",
            "-out",
            "fixture-test-signing.pem",
        ],
    )
    .await;
    for (index, (slug, kind)) in [
        ("sample-app", "laravel_rust_app"),
        ("sample-lib", "laravel_rust_library"),
    ]
    .into_iter()
    .enumerate()
    {
        let url = format!("{ADMIN}/{kind}");
        let image = format!(
            "registry.example/ci/{slug}@sha256:{}",
            if index == 0 { "a".repeat(64) } else { "b".repeat(64) }
        );
        let template_json = json!({ "image": image, "enabled": true, "timeout_seconds": 1800, "revision": 0 });
        app.patch(&url)
            .acting_as(&owner)
            .json(template_json.clone())
            .await
            .assert_forbidden();
        let mut mutable_image = template_json.clone();
        mutable_image["image"] = json!("registry.example/ci/rust:latest");
        app.patch(&url)
            .acting_as(&admin)
            .json(mutable_image)
            .await
            .assert_unprocessable()
            .assert_invalid(&["image"]);
        app.patch(&url)
            .acting_as(&admin)
            .json(template_json.clone())
            .await
            .assert_redirect_to(ADMIN);
        app.patch(&url)
            .acting_as(&admin)
            .json(template_json)
            .await
            .assert_unprocessable()
            .assert_invalid(&["image"]);
        let template = PipelineTemplate::first_where(PipelineTemplate::kind.eq(kind))
            .await?
            .unwrap();
        app.post("/pipeline-example/-/projects")
            .acting_as(&owner)
            .json(json!({
                "name": slug, "slug": slug, "create_initial_repo": true, "repo_name": slug,
                "repo_slug": slug, "repo_kind": kind, "initialize_template": true,
            }))
            .await
            .assert_redirect();
        let full = format!("pipeline-example/{slug}");
        let repo = Repository::find_by_full_path(&full).await?.unwrap();
        let bare = git::bare_repo_path(repo.storage_key);
        let clone = root.join(slug);
        exec(&root, "git", &["clone", bare.to_str().unwrap(), slug]).await;
        exec(&clone, "git", &["config", "user.name", "Pipeline Test"]).await;
        exec(&clone, "git", &["config", "user.email", "pipeline-test@example.test"]).await;
        pipelines::reconcile(&repo, &template).await?;
        let base = format!("/{full}/-");
        app.get(format!("{base}/pipelines"))
            .acting_as(&owner)
            .await
            .assert_ok()
            .assert_inertia()
            .component("repositories/Pipelines")
            .equals("templateEnabled", true)
            .equals("runs", json!([]));
        exec(&clone, "git", &["switch", "-c", "feature/sample"]).await;
        fs::write(clone.join("payload.txt"), "tested on the branch\n").await?;
        exec(&clone, "git", &["add", "payload.txt"]).await;
        exec(&clone, "git", &["commit", "-m", "feat: add the sample"]).await;
        exec(&clone, "git", &["push", "origin", "feature/sample"]).await;
        pipelines::reconcile(&repo, &template).await?;
        pipelines::reconcile(&repo, &template).await?;
        let runs = PipelineRun::query()
            .filter(PipelineRun::repository_id.eq(repo.id))
            .get()
            .await?;
        assert_eq!(runs.len(), 1);
        let run = &runs[0];
        assert_eq!(run.kind, kind);
        assert_eq!(run.image, image);
        assert_eq!(run.status, "queued");
        let progress_url = format!("{base}/pipelines/{}/progress?job=rust-tests", run.id);
        app.get(&progress_url).acting_as(&outsider).await.assert_not_found();
        app.get(format!("{base}/pipelines/0/progress"))
            .acting_as(&owner)
            .await
            .assert_not_found();
        app.get(&progress_url)
            .acting_as(&owner)
            .await
            .assert_ok()
            .assert_header("cache-control", "private, no-store")
            .assert_json_path("selected.run.status", "queued")
            .assert_json_path("selected.artifacts", json!([]))
            .assert_json_path("progress.jobs", json!([]))
            .assert_json_path("progress.output", json!(null));

        let digest = signed_fixture(&root, run, &fixture_key).await?;
        let primary_role = if kind == "laravel_rust_app" {
            "package-linux-arm64"
        } else {
            "package"
        };
        let completed = app.get(&progress_url).acting_as(&owner).await;
        completed.assert_ok().assert_json_path("selected.run.status", "passed");
        assert!(
            completed.json()["selected"]["artifacts"]
                .as_array()
                .unwrap()
                .iter()
                .any(|artifact| artifact["role"] == primary_role && artifact["digest"] == digest)
        );
        let package = PipelineArtifact::first_where(
            PipelineArtifact::run_id.eq(run.id) & PipelineArtifact::role.eq(primary_role),
        )
        .await?
        .unwrap();
        app.get(format!("{base}/artifacts"))
            .acting_as(&owner)
            .await
            .assert_ok()
            .assert_inertia()
            .component("repositories/Artifacts")
            .equals("released", json!([]))
            .equals("testing.0.runId", run.id)
            .equals("testing.0.artifacts.0.digest", &digest);
        app.get(format!("{base}/artifacts/{}", package.id))
            .acting_as(&outsider)
            .await
            .assert_not_found();
        let address = pipelines::registry::blob_path(&root, &digest)?;
        let before = fs::read(&address).await?;
        let total_outputs = PipelineArtifact::query()
            .filter(PipelineArtifact::run_id.eq(run.id))
            .count()
            .await?;

        exec(&clone, "git", &["switch", "main"]).await;
        exec(&clone, "git", &["merge", "--squash", "feature/sample"]).await;
        exec(&clone, "git", &["commit", "-m", "feat: merge the tested sample"]).await;
        let merged = exec(&clone, "git", &["rev-parse", "HEAD"]).await;
        assert_ne!(merged, run.commit_sha);
        assert_eq!(exec(&clone, "git", &["rev-parse", "HEAD^{tree}"]).await, run.tree_sha);
        exec(&clone, "git", &["push", "origin", "main"]).await;
        if index == 0 {
            fs::write(&address, b"tampered").await?;
            pipelines::promote(&repo, &template, &root, "v0.1.0").await?;
            assert!(git_releases::resolve_tag(repo.storage_key, "v0.1.0").await?.is_none());
            fs::write(&address, &before).await?;
            let mut amd64 = PipelineArtifact::first_where(
                PipelineArtifact::run_id.eq(run.id) & PipelineArtifact::role.eq("package-linux-amd64"),
            )
            .await?
            .unwrap();
            update!(amd64 {
                role: "missing-target-fixture"
            })
            .await?;
            pipelines::promote(&repo, &template, &root, "v0.1.0").await?;
            assert!(git_releases::resolve_tag(repo.storage_key, "v0.1.0").await?.is_none());
            update!(amd64 {
                role: "package-linux-amd64"
            })
            .await?;
            let amd64_digest = amd64.digest.clone();
            let amd64_length = amd64.byte_count;
            update!(amd64 {
                digest: &package.digest,
                byte_count: package.byte_count
            })
            .await?;
            pipelines::promote(&repo, &template, &root, "v0.1.0").await?;
            assert!(git_releases::resolve_tag(repo.storage_key, "v0.1.0").await?.is_none());
            update!(amd64 {
                digest: &amd64_digest,
                byte_count: amd64_length
            })
            .await?;
        }
        if kind == "laravel_rust_library" {
            pipelines::promote(&repo, &template, &root, "v0.2.0").await?;
            assert!(git_releases::resolve_tag(repo.storage_key, "v0.2.0").await?.is_none());
            let cursor = PipelineReleaseCursor::first_where(PipelineReleaseCursor::repository_id.eq(repo.id))
                .await?
                .unwrap();
            assert!(cursor.blocked_reason.unwrap().contains("this release requires v0.2.0"));
        }
        pipelines::promote(&repo, &template, &root, "v0.1.0").await?;
        pipelines::promote(&repo, &template, &root, "v0.1.0").await?;
        let releases = RepositoryRelease::query()
            .filter(RepositoryRelease::repository_id.eq(repo.id))
            .get()
            .await?;
        assert_eq!(releases.len(), 1);
        let release = &releases[0];
        assert_eq!(release.commit_sha, merged);
        assert_eq!(release.tag_name, "v0.1.0");
        assert!(
            release
                .notes
                .as_ref()
                .unwrap()
                .contains("feat: merge the tested sample")
        );
        let promotion = PipelinePromotion::first_where(PipelinePromotion::release_id.eq(release.id))
            .await?
            .unwrap();
        assert_eq!(promotion.run_id, run.id);
        assert_eq!(fs::read(&address).await?, before);
        assert_eq!(
            PipelineArtifact::query()
                .filter(PipelineArtifact::run_id.eq(run.id))
                .count()
                .await?,
            total_outputs
        );
        app.get(format!("{base}/releases/{}", release.id))
            .acting_as(&owner)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("release.promoted.runId", run.id)
            .equals("release.promoted.artifacts.0.digest", &digest);
        app.get(format!("{base}/artifacts"))
            .acting_as(&owner)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("released.0.tag", "v0.1.0")
            .equals("released.0.artifacts.0.digest", &digest)
            .equals(
                if kind == "laravel_rust_app" {
                    "released.0.artifacts.2.filename"
                } else {
                    "released.0.artifacts.1.filename"
                },
                "sbom.cdx.json",
            )
            .equals("testing", json!([]));

        if kind == "laravel_rust_library" {
            let version = app::models::CargoVersion::first_where(app::models::CargoVersion::release_id.eq(release.id))
                .await?
                .expect("released crate indexed");
            assert_eq!(version.version, "0.1.0");
            assert_eq!(version.index_entry.0["cksum"], digest);
        }

        fs::write(clone.join("payload.txt"), "different source that was not tested\n").await?;
        exec(&clone, "git", &["commit", "-am", "fix: change the merged source"]).await;
        exec(&clone, "git", &["push", "origin", "main"]).await;
        pipelines::reconcile(&repo, &template).await?;
        pipelines::promote(&repo, &template, &root, "v0.1.0").await?;
        let cursor = PipelineReleaseCursor::first_where(PipelineReleaseCursor::repository_id.eq(repo.id))
            .await?
            .unwrap();
        assert!(cursor.blocked_reason.unwrap().starts_with("No passing branch pipeline"));
        assert!(git_releases::resolve_tag(repo.storage_key, "v0.1.1").await?.is_none());
        assert_eq!(
            PipelineRun::query()
                .filter(PipelineRun::repository_id.eq(repo.id))
                .count()
                .await?,
            1
        );
        if kind == "laravel_rust_app" {
            for ordinal in 1..=10 {
                let sha = format!("{ordinal:040x}");
                let tag = format!("v0.1.{ordinal}");
                let older_version = create!(RepositoryRelease {
                    repository_id: repo.id,
                    tag_name: &tag,
                    tag_object_sha: &sha,
                    commit_sha: &sha,
                    title: &tag,
                })
                .await?;
                create!(PipelinePromotion {
                    repository_id: repo.id,
                    run_id: run.id,
                    release_id: Some(older_version.id),
                    commit_sha: &sha,
                    tag_name: &tag,
                    notes: "Fixture version",
                })
                .await?;
            }
            let response = app.get(format!("{base}/artifacts")).acting_as(&owner).await;
            let page = response.assert_ok().assert_inertia();
            page.equals("released.0.tag", "v0.1.10")
                .equals("released.9.tag", "v0.1.1");
            let cursor = page.prop("olderRelease").unwrap().as_u64().unwrap();
            app.get(format!("{base}/artifacts?before_release={cursor}"))
                .acting_as(&owner)
                .await
                .assert_ok()
                .assert_inertia()
                .equals("released.0.tag", "v0.1.0")
                .equals("released.0.artifacts.0.digest", &digest)
                .equals(
                    if kind == "laravel_rust_app" {
                        "released.0.artifacts.2.filename"
                    } else {
                        "released.0.artifacts.1.filename"
                    },
                    "sbom.cdx.json",
                )
                .equals("olderRelease", json!(null));
        }
        git::delete_bare_repo(repo.storage_key).await?;
    }
    fs::remove_dir_all(root).await?;
    Ok(())
}
