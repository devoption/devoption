use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use laravel::db;
use laravel::model::update;
use serde::Serialize;
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::time::timeout;

use crate::models::{PipelineArtifact, PipelineRun, PipelineTemplate, Repository};
use crate::support::git;

use super::{progress, registry, valid_image};

const RUNNER: &str = include_str!("runner.sh");
const MAX_SOURCE_BYTES: u64 = 256 * 1024 * 1024;

pub struct Settings {
    pub root: PathBuf,
    signing_key: PathBuf,
}

impl Settings {
    pub async fn load() -> laravel::Result<Self> {
        let root = super::root();
        fs::create_dir_all(&root).await?;
        let root = fs::canonicalize(root).await?;
        if root.to_string_lossy().contains(',') {
            return Err(laravel::Error::msg("Pipeline storage path cannot contain commas"));
        }
        let signing_key = std::env::var_os("DEVOPTION_PIPELINE_SIGNING_KEY")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or_else(|| {
                laravel::Error::msg("Set DEVOPTION_PIPELINE_SIGNING_KEY to an existing absolute PEM path")
            })?;
        if !fs::metadata(&signing_key).await?.is_file() {
            return Err(laravel::Error::msg("Pipeline signing key must be a file"));
        }
        openssl(&[
            "pkey".as_ref(),
            "-in".as_ref(),
            signing_key.as_os_str(),
            "-pubout".as_ref(),
        ])
        .await?;
        let docker = timeout(
            Duration::from_secs(10),
            Command::new("docker")
                .args(["info", "--format", "{{.ServerVersion}}"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .status(),
        )
        .await;
        if !matches!(docker, Ok(Ok(status)) if status.success()) {
            return Err(laravel::Error::msg(
                "The pipeline worker cannot reach its Docker daemon",
            ));
        }
        Ok(Self { root, signing_key })
    }
}

pub async fn recover_interrupted() -> laravel::Result<()> {
    update!(PipelineRun::query().filter(PipelineRun::status.eq("running")) { status: "failed", message: "The build worker stopped. Retry this run." }).await?;
    Ok(())
}

pub async fn work(settings: &Settings) -> laravel::Result<bool> {
    let Some(run) = PipelineRun::query()
        .filter(PipelineRun::status.eq("queued"))
        .order_by(PipelineRun::id)
        .first()
        .await?
    else {
        return Ok(false);
    };
    let log = progress::live_path(&settings.root, run.repository_id, run.id);
    fs::create_dir_all(log.parent().expect("live log directory")).await?;
    match fs::remove_file(&log).await {
        Ok(()) => (),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
        Err(error) => return Err(error.into()),
    }
    let claimed = db::transaction(async |_| {
        let claimed = update!(PipelineRun::query().filter(PipelineRun::id.eq(run.id) & PipelineRun::status.eq("queued")) { status: "running", message: None::<String> }).await? == 1;
        // A failed run can be retried with the same ID. Don't expose old logs if this attempt stops.
        if claimed {
            PipelineArtifact::query().filter(PipelineArtifact::run_id.eq(run.id)).delete().await?;
        }
        Ok(claimed)
    }).await?;
    if !claimed {
        return Ok(true);
    }
    let mut dir = settings.root.join("work");
    fs::create_dir_all(&dir).await?;
    dir.push(laravel::str::uuid7().to_string());
    fs::create_dir(&dir).await?;
    let result = execute(settings, &run, &dir, &log).await;
    let (blobs, message) = match result {
        Ok(outcome) => outcome,
        Err(error) => {
            tracing::warn!(pipeline_run = run.id, %error, "Pipeline execution failed");
            let evidence = registry::store(&settings.root, &log, "log", "worker.log").await.ok();
            (
                evidence.into_iter().collect(),
                Some("The worker could not complete this run. See the worker log.".to_owned()),
            )
        }
    };
    let archived = blobs.iter().any(|blob| blob.role == "log");
    let _ = fs::remove_dir_all(&dir).await;
    db::transaction(async |_| {
        registry::register(&run, blobs).await?;
        let status = if message.is_none() { "passed" } else { "failed" };
        update!(PipelineRun::query().filter(PipelineRun::id.eq(run.id) & PipelineRun::status.eq("running")) { status, message }).await?;
        Ok(())
    }).await?;
    if archived {
        let _ = fs::remove_file(log).await;
    }
    Ok(true)
}

async fn execute(
    settings: &Settings,
    run: &PipelineRun,
    dir: &Path,
    log: &Path,
) -> laravel::Result<(Vec<registry::Blob>, Option<String>)> {
    let template = PipelineTemplate::first_where(PipelineTemplate::kind.eq(&run.kind)).await?;
    if !template.is_some_and(|template| {
        template.enabled && template.revision == run.template_revision && template.image == run.image
    }) || !valid_image(&run.image)
    {
        return Ok((
            Vec::new(),
            Some("The template changed. Queue a run with the current template.".to_owned()),
        ));
    }
    let repository = Repository::find_or_fail(run.repository_id).await?;
    let bare = git::bare_repo_path(repository.storage_key);
    if super::git_tree(&bare, &run.commit_sha).await? != run.tree_sha {
        return Err(laravel::Error::msg("Pinned source tree no longer matches the run"));
    }
    let archive = dir.join("source.tar");
    source_archive(&bare, &run.tree_sha, &archive).await?;
    let runner = dir.join("runner.sh");
    fs::write(&runner, RUNNER).await?;
    let outputs = dir.join("output");
    fs::create_dir(&outputs).await?;
    let status = container(run, dir, &archive, &runner, &outputs, log).await;
    let mut blobs = Vec::new();
    let success = match status {
        Ok(success) => success,
        Err(error) => {
            tracing::warn!(pipeline_run = run.id, %error, "Pipeline container failed");
            if fs::symlink_metadata(log).await.is_ok() {
                blobs.push(registry::store(&settings.root, log, "log", "worker.log").await?);
            }
            return Ok((
                blobs,
                Some("The container was interrupted or could not be started.".into()),
            ));
        }
    };
    for (role, path) in registry::required_outputs(&run.kind) {
        let filename = if role == "package" { "library.crate" } else { path };
        // Failed runs can retain evidence, but an incomplete package must not enter the registry.
        if registry::is_package(role) && !success {
            continue;
        }
        let output = outputs.join(path);
        if fs::symlink_metadata(&output).await.is_ok() {
            if let Some(arch) = registry::package_architecture(role)
                && registry::bundle_architecture(output.clone()).await? != Some(arch)
            {
                continue;
            }
            blobs.push(registry::store(&settings.root, &output, role, filename).await?);
        }
    }
    if fs::symlink_metadata(log).await.is_ok() {
        blobs.push(registry::store(&settings.root, log, "log", "worker.log").await?);
    }
    if !success {
        return Ok((
            blobs,
            Some("One or more pipeline stages failed. See the run log and reports.".into()),
        ));
    }
    if !registry::required_outputs(&run.kind).all(|(role, _)| {
        blobs
            .iter()
            .any(|b| b.role == role && (b.byte_count > 0 || role == "doctests"))
    }) {
        blobs.retain(|blob| !registry::is_package(&blob.role));
        return Ok((
            blobs,
            Some("The runner did not produce all required reports and architecture-matched packages.".into()),
        ));
    }
    sign(settings, run, dir, &mut blobs).await?;
    Ok((blobs, None))
}

async fn source_archive(bare: &Path, tree: &str, archive: &Path) -> laravel::Result<()> {
    let mut child = Command::new("git")
        .current_dir(bare)
        .args([
            "--no-replace-objects",
            "-c",
            "core.hooksPath=/dev/null",
            "archive",
            "--format=tar",
            tree,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let stdout = child.stdout.take().expect("Git archive stdout is piped");
    timeout(Duration::from_secs(60), async {
        let mut file = fs::File::create(archive).await?;
        let bytes = tokio::io::copy(&mut stdout.take(MAX_SOURCE_BYTES + 1), &mut file).await?;
        if bytes > MAX_SOURCE_BYTES || !child.wait().await?.success() {
            return Err(laravel::Error::msg("Git archive failed or exceeded its size limit"));
        }
        Ok(())
    })
    .await
    .map_err(|_| laravel::Error::msg("Git archive timed out"))?
}

#[cfg(unix)]
async fn container(
    run: &PipelineRun,
    dir: &Path,
    archive: &Path,
    runner: &Path,
    outputs: &Path,
    log: &Path,
) -> laravel::Result<bool> {
    use std::os::unix::fs::MetadataExt;

    let meta = fs::metadata(dir).await?;
    if meta.uid() == 0 {
        return Err(laravel::Error::msg("The build worker must run as a non-root user"));
    }
    let user = format!("{}:{}", meta.uid(), meta.gid());
    let name = format!("devoption-build-{}", laravel::str::uuid7());
    let mut command = Command::new("docker");
    command.args([
        "run",
        "--pull=never",
        "--name",
        &name,
        "--network=none",
        "--ipc=private",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges=true",
        "--no-healthcheck",
        "--pids-limit=512",
        "--memory=6g",
        "--cpus=4",
        "--log-driver=none",
        "--user",
        &user,
        "--entrypoint",
        "/bin/sh",
    ]);
    for (path, dest, read_only) in [
        (archive, "/pipeline-source.tar", true),
        (runner, "/pipeline-runner.sh", true),
        (outputs, "/out", false),
    ] {
        let path = path
            .to_str()
            .ok_or_else(|| laravel::Error::msg("Build paths must be UTF-8"))?;
        command.arg("--mount").arg(format!(
            "type=bind,src={path},dst={dest}{}",
            if read_only { ",readonly" } else { "" }
        ));
    }
    let mut child = command
        .args([&run.image, "/pipeline-runner.sh", &run.kind])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()?;
    let stdout = child.stdout.take().expect("Container stdout is piped");
    let result = timeout(Duration::from_secs(run.timeout_seconds as u64), async {
        let mut out = fs::File::create(log).await?;
        let mut tracked = stdout.take(progress::MAX_LOG_BYTES);
        tokio::io::copy(&mut tracked, &mut out).await?;
        out.flush().await?;
        let mut rest = tracked.into_inner();
        tokio::io::copy(&mut rest, &mut tokio::io::sink()).await?;
        Ok::<_, laravel::Error>(child.wait().await?.success())
    })
    .await;
    if result.is_err() {
        let _ = child.kill().await;
    }
    let removed = timeout(
        Duration::from_secs(30),
        Command::new("docker")
            .args(["rm", "-fv", &name])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .status(),
    )
    .await;
    if !matches!(removed, Ok(Ok(status)) if status.success()) {
        return Err(laravel::Error::msg("Could not confirm the build container was removed"));
    }
    match result {
        Ok(result) => result,
        Err(_) => Err(laravel::Error::msg("Build container timed out")),
    }
}

#[cfg(not(unix))]
async fn container(_: &PipelineRun, _: &Path, _: &Path, _: &Path, _: &Path, _: &Path) -> laravel::Result<bool> {
    Err(laravel::Error::msg("The pipeline worker requires a Unix host"))
}

#[derive(Serialize)]
struct Manifest<'a> {
    schema: u8,
    repository_id: u64,
    run_id: u64,
    branch: &'a str,
    commit: &'a str,
    tree: &'a str,
    image: &'a str,
    template_revision: i64,
    runner_sha256: String,
    outputs: &'a [registry::Blob],
}

async fn sign(
    settings: &Settings,
    run: &PipelineRun,
    dir: &Path,
    blobs: &mut Vec<registry::Blob>,
) -> laravel::Result<()> {
    use sha2::{Digest, Sha256};

    let manifest = dir.join("provenance.json");
    let signature = dir.join("provenance.sig");
    let public = dir.join("signer.pem");
    fs::write(
        &manifest,
        serde_json::to_vec_pretty(&Manifest {
            schema: 1,
            repository_id: run.repository_id,
            run_id: run.id,
            branch: &run.branch,
            commit: &run.commit_sha,
            tree: &run.tree_sha,
            image: &run.image,
            template_revision: run.template_revision,
            runner_sha256: hex::encode(Sha256::digest(RUNNER)),
            outputs: blobs,
        })?,
    )
    .await?;
    openssl(&[
        "pkey".as_ref(),
        "-in".as_ref(),
        settings.signing_key.as_os_str(),
        "-pubout".as_ref(),
        "-out".as_ref(),
        public.as_os_str(),
    ])
    .await?;
    openssl(&[
        "dgst".as_ref(),
        "-sha256".as_ref(),
        "-sign".as_ref(),
        settings.signing_key.as_os_str(),
        "-out".as_ref(),
        signature.as_os_str(),
        manifest.as_os_str(),
    ])
    .await?;
    verify_signature(&manifest, &signature, &public).await?;
    for (role, path) in registry::SIGNED_OUTPUTS {
        blobs.push(registry::store(&settings.root, &dir.join(path), role, path).await?);
    }
    Ok(())
}

pub async fn verify_signature(manifest: &Path, signature: &Path, public: &Path) -> laravel::Result<()> {
    openssl(&[
        "dgst".as_ref(),
        "-sha256".as_ref(),
        "-verify".as_ref(),
        public.as_os_str(),
        "-signature".as_ref(),
        signature.as_os_str(),
        manifest.as_os_str(),
    ])
    .await
}

async fn openssl(args: &[&std::ffi::OsStr]) -> laravel::Result<()> {
    let mut command = Command::new("openssl");
    let status = timeout(
        Duration::from_secs(10),
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .status(),
    )
    .await
    .map_err(|_| laravel::Error::msg("OpenSSL timed out"))??;
    if !status.success() {
        return Err(laravel::Error::msg(
            "OpenSSL could not sign or verify the pipeline manifest",
        ));
    }
    Ok(())
}
