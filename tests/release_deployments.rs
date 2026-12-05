use app::models::{
    Cluster, ClusterGrant, ClusterNode, ClusterScope, NodeArchitecture, Organization, PipelinePromotion, PipelineRun,
    ReleaseDeployment, Repository, RepositoryRelease, User,
};
use app::support::{infrastructure, pipelines};
use flate2::{Compression, write::GzEncoder};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn release_deployments_are_bound_to_the_granted_node_and_promoted_bytes(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().member().create().await?;
    let outsider = User::factory().member().create().await?;
    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({"name": "Release Deployments", "owner_id": owner.id}))
        .await
        .assert_redirect();
    let org = Organization::find_by_full_path("release-deployments").await?.unwrap();
    app.post(format!("/{}/-/projects", org.full_path))
        .acting_as(&owner)
        .json(json!({
            "name": "Example", "slug": "example", "create_initial_repo": true,
            "repo_name": "App", "repo_slug": "app", "repo_kind": "laravel_rust_app",
        }))
        .await
        .assert_redirect();
    let repo = Repository::find_by_full_path("release-deployments/app").await?.unwrap();
    let sha = "a".repeat(40);
    let tag = "v1.0.0";
    let release = create!(RepositoryRelease {
        repository_id: repo.id,
        tag_name: tag,
        tag_object_sha: &sha,
        commit_sha: &sha,
        title: tag,
        notes: None::<String>,
        documentation: None::<app::models::ReleaseDocumentation>,
        created_by: Some(owner.id),
    })
    .await?;
    let run = create!(PipelineRun {
        repository_id: repo.id,
        branch: "candidate",
        commit_sha: &sha,
        tree_sha: "b".repeat(40),
        kind: repo.kind.key(),
        image: "sha256:fixture",
        timeout_seconds: 60,
        template_revision: 1i64,
        status: "passed",
        message: None::<String>,
    })
    .await?;
    create!(PipelinePromotion {
        repository_id: repo.id,
        run_id: run.id,
        release_id: Some(release.id),
        commit_sha: &sha,
        tag_name: tag,
        notes: "",
    })
    .await?;
    let root = pipelines::root();
    let fixture = root.join(format!("deploy-fixture-{}", repo.storage_key));
    tokio::fs::create_dir_all(&fixture).await?;
    let package = package_for(62);
    tokio::fs::write(fixture.join("package"), &package).await?;
    tokio::fs::write(fixture.join("manifest"), b"manifest fixture").await?;
    tokio::fs::write(fixture.join("signature"), b"signature fixture").await?;
    let mut blobs = Vec::new();
    for role in ["package", "manifest", "signature"] {
        blobs.push(pipelines::registry::store(&root, &fixture.join(role), role, role).await?);
    }
    let digest = blobs[0].digest.clone();
    pipelines::registry::register(&run, blobs).await?;
    let shared = cluster("Granted").await?;
    let private = cluster("Not granted").await?;
    let (mut node, credential) = node(&shared, "one", NodeArchitecture::Aarch64).await?;
    let (other, other_credential) = crate::node(&private, "another", NodeArchitecture::X86_64).await?;
    let create_url = format!("{}/-/releases/{}/deployments", repo.url(), release.id);
    let form = json!({"cluster_id": shared.id});
    app.post(&create_url).await.assert_redirect_to("/login");
    app.post(&create_url)
        .acting_as(&outsider)
        .json(form.clone())
        .await
        .assert_not_found();
    app.post(&create_url)
        .acting_as(&owner)
        .json(form.clone())
        .await
        .assert_not_found();
    let grant = create!(ClusterGrant {
        cluster_id: shared.id,
        organization_id: None::<u64>,
        project_id: Some(repo.project_id),
    })
    .await?;
    app.post(&create_url)
        .acting_as(&owner)
        .json(form.clone())
        .await
        .assert_unprocessable()
        .assert_invalid(&["cluster_id"]);
    update!(node {
        architecture: NodeArchitecture::X86_64
    })
    .await?;
    let prefix = format!("/api/v1/infrastructure/nodes/{}/deployments", node.id);
    let claim = format!("{prefix}/claim");
    app.post(&create_url)
        .acting_as(&owner)
        .json(form.clone())
        .await
        .assert_unprocessable()
        .assert_invalid(&["cluster_id"]);
    app.post(&claim).token(&credential).await.assert_status(204);
    let release_url = format!("{}/-/releases/{}", repo.url(), release.id);
    app.get(&release_url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("deployments.targets.0.available", true)
        .has_count("deployments.runs", 0);
    app.post(&create_url)
        .acting_as(&owner)
        .json(form.clone())
        .await
        .assert_redirect_to(&release_url);
    app.post(&create_url)
        .acting_as(&owner)
        .json(form.clone())
        .await
        .assert_unprocessable()
        .assert_invalid(&["cluster_id"]);
    let deployment = ReleaseDeployment::first_where(ReleaseDeployment::release_id.eq(release.id))
        .await?
        .unwrap();
    assert_eq!(deployment.digest, digest);
    assert_eq!(deployment.node_id, node.id);
    assert_eq!(deployment.requested_by, Some(owner.id));

    let fetch = format!("{prefix}/{}/files/package", deployment.id);
    let result = format!("{prefix}/{}/result", deployment.id);
    app.post(&claim).await.assert_status(401);
    app.post(&claim).token(&other_credential).await.assert_status(401);
    app.get(&fetch).token(&credential).await.assert_not_found();
    app.get(format!(
        "/api/v1/infrastructure/nodes/{}/deployments/{}/files/package",
        other.id, deployment.id
    ))
    .token(&other_credential)
    .await
    .assert_not_found();
    for _ in 0..2 {
        let claimed = app.post(&claim).token(&credential).await;
        claimed.assert_ok();
        assert_eq!(claimed.json()["digest"], digest);
        assert_eq!(claimed.json()["id"], deployment.id);
    }
    let downloaded = app.get(&fetch).token(&credential).await;
    downloaded.assert_ok();
    assert_eq!(
        downloaded.header("content-length"),
        Some(package.len().to_string().as_str())
    );
    let manifest = app.get(fetch.replace("package", "manifest")).token(&credential).await;
    manifest.assert_ok();
    assert_eq!(manifest.text(), "manifest fixture");
    app.get(fetch.replace("package", "sbom"))
        .token(&credential)
        .await
        .assert_not_found();
    app.post(&result)
        .token(&credential)
        .json(json!({"outcome": "arbitrary log"}))
        .await
        .assert_unprocessable();
    for _ in 0..2 {
        app.post(&result)
            .token(&credential)
            .json(json!({"outcome": "healthy"}))
            .await
            .assert_status(204);
    }
    app.get(&release_url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("deployments.runs.0.status", "succeeded");

    let endpoint = "http://127.0.0.1:18480/";
    let observe = format!("{prefix}/observations");
    let metrics = json!({
        "cpu_count": 2, "load_millis": 750, "memory_used": 4096, "memory_total": 8192,
        "disk_used": 12288, "disk_total": 32768
    });
    let observation = json!({
        "resources": metrics,
        "apps": [{"deployment_id": deployment.id, "healthy": true, "endpoint": endpoint, "logs": "app started"}],
    });
    app.post(&observe).json(observation.clone()).await.assert_status(401);
    app.post(format!(
        "/api/v1/infrastructure/nodes/{}/deployments/observations",
        other.id
    ))
    .token(&other_credential)
    .json(observation.clone())
    .await
    .assert_not_found();
    for endpoint in [
        "javascript:alert(1)",
        "http://example.test",
        "https://user:secret@example.test/",
        "https://example.test/?key=secret",
    ] {
        let mut unsafe_url = observation.clone();
        unsafe_url["apps"][0]["endpoint"] = json!(endpoint);
        app.post(&observe)
            .token(&credential)
            .json(unsafe_url)
            .await
            .assert_unprocessable();
    }
    let mut oversized = observation.clone();
    oversized["apps"][0]["logs"] = json!("X".repeat(8193));
    app.post(&observe)
        .token(&credential)
        .json(oversized)
        .await
        .assert_unprocessable();
    app.post(&observe)
        .token(&credential)
        .json(observation.clone())
        .await
        .assert_status(204);
    app.get(&release_url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("deployments.runs.0.node", &node.name)
        .equals("deployments.runs.0.endpoint", endpoint)
        .equals("deployments.runs.0.health", "healthy")
        .equals("deployments.runs.0.logs", "app started");
    let admin_cluster = format!("/admin/infrastructure/clusters/{}", shared.id);
    app.get(&admin_cluster).acting_as(&owner).await.assert_forbidden();
    app.get(&admin_cluster)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("nodes.0.resources.cpuCount", 2)
        .equals("nodes.0.resources.load", 0.75);
    app.post(format!("/{}/-/members", org.full_path))
        .acting_as(&owner)
        .form([("email", outsider.email.as_str()), ("role", "member")])
        .await
        .assert_redirect();
    app.get(&release_url)
        .acting_as(&outsider)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("deployments", json!(null));
    let old_sample = laravel::now().minus(2.minutes()).timestamp();
    update!(app::models::DeploymentObservation::query().filter(app::models::DeploymentObservation::deployment_id.eq(deployment.id)) {
        sampled_at: old_sample
    }).await?;
    app.get(&release_url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("deployments.runs.0.endpoint", json!(null))
        .equals("deployments.runs.0.health", "stale");

    app.post(&create_url)
        .acting_as(&owner)
        .json(form)
        .await
        .assert_redirect_to(&release_url);
    grant.delete().await?;
    app.post(&claim).token(&credential).await.assert_status(204);
    app.get(&release_url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("deployments.runs.0.diagnostic", "placement_changed");
    // Use a dual-architecture release with both nodes ready to see which digest is assigned.
    let legacy = app::models::PipelineArtifact::first_where(
        app::models::PipelineArtifact::run_id.eq(run.id) & app::models::PipelineArtifact::role.eq("package"),
    )
    .await?
    .unwrap();
    update!(app::models::PipelineArtifact::query().filter(app::models::PipelineArtifact::id.eq(legacy.id)) {
        role: "package-linux-amd64"
    })
    .await?;
    let arm = package_for(183);
    tokio::fs::write(fixture.join("arm"), &arm).await?;
    let arm = pipelines::registry::store(
        &root,
        &fixture.join("arm"),
        "package-linux-arm64",
        "app-linux-arm64.tar.gz",
    )
    .await?;
    let arm_digest = arm.digest.clone();
    pipelines::registry::register(&run, vec![arm]).await?;
    create!(ClusterGrant {
        cluster_id: shared.id,
        organization_id: None::<u64>,
        project_id: Some(repo.project_id)
    })
    .await?;
    create!(ClusterGrant {
        cluster_id: private.id,
        organization_id: None::<u64>,
        project_id: Some(repo.project_id)
    })
    .await?;
    update!(node {
        architecture: NodeArchitecture::Aarch64
    })
    .await?;
    let other_claim = format!("/api/v1/infrastructure/nodes/{}/deployments/claim", other.id);
    app.post(&other_claim).token(&other_credential).await.assert_status(204);
    for (cluster, expected, url, token) in [
        (&shared, &arm_digest, &claim, &credential),
        (&private, &digest, &other_claim, &other_credential),
    ] {
        app.post(&create_url)
            .acting_as(&owner)
            .json(json!({"cluster_id": cluster.id}))
            .await
            .assert_redirect_to(&release_url);
        app.post(url)
            .token(token)
            .await
            .assert_ok()
            .assert_json_path("digest", expected.as_str());
    }
    tokio::fs::remove_dir_all(fixture).await?;
    Ok(())
}

async fn cluster(name: &str) -> laravel::Result<Cluster> {
    create!(Cluster {
        name,
        scope: ClusterScope::Shared,
        organization_id: None::<u64>,
        project_id: None::<u64>
    })
    .await
}

async fn node(cluster: &Cluster, name: &str, architecture: NodeArchitecture) -> laravel::Result<(ClusterNode, String)> {
    let now = laravel::now();
    let credential = infrastructure::token(infrastructure::NODE_PREFIX);
    let node = create!(ClusterNode {
        cluster_id: cluster.id,
        name,
        architecture,
        invitation_hash: None::<String>,
        invitation_expires_at: None::<laravel::time::Timestamp>,
        credential_hash: Some(infrastructure::token_digest(&credential)),
        credential_expires_at: Some(now.plus(1.days()).timestamp()),
        last_seen_at: Some(now.timestamp()),
        revoked_at: None::<laravel::time::Timestamp>,
    })
    .await?;
    Ok((node, credential))
}

fn package_for(machine: u8) -> Vec<u8> {
    let mut builder = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    let mut header = tar::Header::new_gnu();
    let mut elf = [0u8; 20];
    elf[..6].copy_from_slice(b"\x7fELF\x02\x01");
    elf[18] = machine;
    header.set_size(elf.len() as u64);
    header.set_mode(0o755);
    header.set_cksum();
    builder.append_data(&mut header, "./bin/app", elf.as_slice()).unwrap();
    builder.into_inner().unwrap().finish().unwrap()
}
