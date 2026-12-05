use app::models::{PipelineArtifact, PipelineRun, Repository, User};
use app::support::{git, pipelines};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use tokio::fs;

#[laravel::test]
async fn readers_can_inspect_archived_reports_without_downloading_them(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().member().create().await?;
    let outsider = User::factory().member().create().await?;
    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({ "name": "Report Samples", "owner_id": owner.id }))
        .await
        .assert_redirect_to("/report-samples");
    app.post("/report-samples/-/projects")
        .acting_as(&owner)
        .json(json!({ "name": "Sample", "create_initial_repo": true, "repo_name": "Sample", "repo_slug": "sample" }))
        .await
        .assert_redirect();
    let repository = Repository::find_by_full_path("report-samples/sample").await?.unwrap();
    let sha = "a".repeat(40);
    let run = create!(PipelineRun {
        repository_id: repository.id,
        branch: "feature",
        commit_sha: &sha,
        tree_sha: &sha,
        kind: "laravel_rust_app",
        image: format!("sha256:{}", "0".repeat(64)),
        timeout_seconds: 30,
        template_revision: 1,
        status: "passed",
    })
    .await?;
    let root = pipelines::root();
    let input = root.join("input");
    fs::create_dir_all(&input).await?;
    let roles = [
        (
            "sbom",
            r#"{"bomFormat":"CycloneDX","components":[
            {"type":"library","name":"serde","version":"1.0.0","purl":"pkg:cargo/serde@1.0.0"},
            {"type":"library","name":"react","version":"19","purl":"pkg:npm/react@19",
             "components":[{"type":"library","name":"nested","version":"1.0.0"}]}
        ]}"#,
        ),
        (
            "vulnerabilities",
            r#"{"SchemaVersion":2,"Results":[{"Target":"Cargo.lock","Vulnerabilities":null},
            {"Target":"package-lock.json","Vulnerabilities":[
            {"VulnerabilityID":"CVE-EXAMPLE-LOW","PkgName":"pkg","Severity":"LOW","InstalledVersion":"1.0.0"},
            {"VulnerabilityID":"CVE-EXAMPLE-HIGH","PkgName":"pkg","Severity":"HIGH","InstalledVersion":"1.0.0","FixedVersion":"1.0.1"}
        ]}]}"#,
        ),
        (
            "coverage",
            r#"{"type":"llvm.coverage.json.export","data":[{"totals":{"lines":{"count":8,"covered":6},
            "functions":{"count":2,"covered":1},"regions":{"count":10,"covered":6}},"files":[
            {"filename":"/tmp/jobs/source/src/lib.rs","summary":{"lines":{"count":8,"covered":6},
            "functions":{"count":2,"covered":1},"regions":{"count":10,"covered":6}}}
        ]}]}"#,
        ),
        (
            "tests",
            r#"<?xml version="1.0"?><testsuites><testsuite name="sample"><testcase name="works"/>
            <testcase name="fails"><failure>private output is not rendered</failure></testcase>
            <testcase name="ignored"><skipped/></testcase></testsuite></testsuites>"#,
        ),
        (
            "doctests",
            "test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s\n",
        ),
    ];
    let mut blobs = Vec::new();
    for (role, content) in roles {
        let path = input.join(role);
        fs::write(&path, content).await?;
        blobs.push(pipelines::registry::store(&root, &path, role, role).await?);
    }
    pipelines::registry::register(&run, blobs).await?;

    let url = format!("/report-samples/sample/-/pipelines/{}/reports", run.id);
    app.get(&url).await.assert_redirect_to("/login");
    app.get(&url).acting_as(&outsider).await.assert_not_found();
    app.get("/report-samples/sample/-/pipelines/0/reports")
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.get(&url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("dependencies.state", "ready")
        .assert_json_path("dependencies.data.total", 3)
        .assert_json_path("dependencies.data.components.2.ecosystem", "cargo")
        .assert_json_path("vulnerabilities.data.total", 2)
        .assert_json_path("vulnerabilities.data.targets", 2)
        .assert_json_path("vulnerabilities.data.high", 1)
        .assert_json_path("vulnerabilities.data.findings.0.fixed", "1.0.1")
        .assert_json_path("coverage.data.totals.lines.covered", 6)
        .assert_json_path("coverage.data.files.0.path", "src/lib.rs")
        .assert_json_path("tests.data.counts.passed", 1)
        .assert_json_path("tests.data.counts.failed", 1)
        .assert_json_path("tests.data.counts.skipped", 1)
        .assert_json_path("tests.data.failures.0.name", "fails")
        .assert_json_path("doctests.data.passed", 2)
        .assert_json_path("doctests.data.skipped", 1);

    let role = |name: &str| PipelineArtifact::run_id.eq(run.id) & PipelineArtifact::role.eq(name);
    let malformed = input.join("invalid");
    fs::write(&malformed, "not a coverage report").await?;
    let blob = pipelines::registry::store(&root, &malformed, "coverage", "coverage").await?;
    update!(PipelineArtifact::query().filter(role("coverage")) { digest: &blob.digest, byte_count: blob.byte_count })
        .await?;
    PipelineArtifact::query().filter(role("doctests")).delete().await?;
    let clean = input.join("clean");
    fs::write(
        &clean,
        r#"{"SchemaVersion":2,"Results":[{"Target":"Cargo.lock","Vulnerabilities":null}]}"#,
    )
    .await?;
    let blob = pipelines::registry::store(&root, &clean, "vulnerabilities", "vulnerabilities").await?;
    update!(PipelineArtifact::query().filter(role("vulnerabilities")) { digest: &blob.digest, byte_count: blob.byte_count }).await?;
    app.get(&url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_json_path("coverage.state", "unavailable")
        .assert_json_path("doctests.state", "missing")
        .assert_json_path("vulnerabilities.state", "ready")
        .assert_json_path("vulnerabilities.data.total", 0);

    update!(PipelineRun::query().filter(PipelineRun::id.eq(run.id)) { status: "queued" }).await?;
    app.get(&url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_json_path("tests.state", "missing");
    git::delete_bare_repo(repository.storage_key).await?;
    fs::remove_dir_all(root).await?;
    Ok(())
}
