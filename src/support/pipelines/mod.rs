pub mod progress;
mod promotion;
pub mod registry;
pub mod reports;
mod worker;

use std::path::{Path, PathBuf};

use laravel::db;
use laravel::model::{create, update};

use crate::models::{PipelineReleaseCursor, PipelineRun, PipelineTemplate, Repository};
use crate::support::{git, git_releases};

pub use promotion::{promote, valid_first_tag};
pub use worker::{Settings, recover_interrupted, work};

pub const KINDS: [&str; 2] = ["laravel_rust_app", "laravel_rust_library"];

pub fn valid_image(value: &str) -> bool {
    if let Some(id) = value.strip_prefix("sha256:") {
        return registry::valid_digest(id);
    }
    let Some((name, digest)) = value.split_once("@sha256:") else {
        return false;
    };
    !name.is_empty()
        && !name.starts_with(['-', '/', '.'])
        && name.contains('/')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"./_:-".contains(&b))
        && registry::valid_digest(digest)
}

pub fn root() -> PathBuf {
    if laravel::config().app.env == laravel::config::app::Environment::Testing {
        return std::env::temp_dir().join(format!("devoption-test-pipelines-{}", std::process::id()));
    }

    std::env::var_os("DEVOPTION_PIPELINE_STORAGE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("storage/pipelines"))
}

pub async fn reconcile(repository: &Repository, template: &PipelineTemplate) -> laravel::Result<()> {
    if !template.enabled || template.kind != repository.kind.key() {
        return Ok(());
    }
    let bare = git::bare_repo_path(repository.storage_key);
    if !bare.is_dir() {
        return Ok(());
    }
    if let Some(main) = git_commit(&bare, "refs/heads/main").await?
        && !PipelineReleaseCursor::query()
            .filter(PipelineReleaseCursor::repository_id.eq(repository.id))
            .exists()
            .await?
    {
        insert_once(
            create!(PipelineReleaseCursor {
                repository_id: repository.id,
                commit_sha: main
            })
            .await,
        )?;
    }
    for branch in git_releases::branch_heads(repository.storage_key).await? {
        if branch.name == "main" {
            continue;
        }
        if PipelineRun::query()
            .filter(
                PipelineRun::repository_id.eq(repository.id)
                    & PipelineRun::branch.eq(&branch.name)
                    & PipelineRun::commit_sha.eq(&branch.commit_sha)
                    & PipelineRun::template_revision.eq(template.revision),
            )
            .exists()
            .await?
        {
            continue;
        }
        let tree = git_tree(&bare, &branch.commit_sha).await?;
        insert_once(
            create!(PipelineRun {
                repository_id: repository.id,
                branch: branch.name,
                commit_sha: branch.commit_sha,
                tree_sha: tree,
                kind: &template.kind,
                image: &template.image,
                timeout_seconds: template.timeout_seconds,
                template_revision: template.revision,
                status: "queued",
            })
            .await,
        )?;
    }
    Ok(())
}

pub async fn retry(repository_id: u64, run_id: u64) -> laravel::Result<bool> {
    let filter =
        PipelineRun::repository_id.eq(repository_id) & PipelineRun::id.eq(run_id) & PipelineRun::status.eq("failed");
    Ok(update!(PipelineRun::query().filter(filter) { status: "queued", message: None::<String> }).await? == 1)
}

fn insert_once<T>(result: laravel::Result<T>) -> laravel::Result<()> {
    match result {
        Ok(_) => Ok(()),
        Err(error) if db::is_unique_violation(&error) => Ok(()),
        Err(error) => Err(error),
    }
}

async fn git_commit(bare: &Path, reference: &str) -> laravel::Result<Option<String>> {
    let spec = format!("{reference}^{{commit}}");
    git_releases::run(bare, &["rev-parse", "--verify", "--end-of-options", &spec], 1024)
        .await?
        .map(|bytes| parse_oid(&bytes))
        .transpose()
}

async fn git_tree(bare: &Path, commit: &str) -> laravel::Result<String> {
    let spec = format!("{commit}^{{tree}}");
    parse_oid(&git_output(bare, &["rev-parse", "--verify", "--end-of-options", &spec], 1024).await?)
}

fn parse_oid(bytes: &[u8]) -> laravel::Result<String> {
    let value = std::str::from_utf8(bytes)?.trim_end_matches('\n');
    if matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return Ok(value.to_owned());
    }
    Err(laravel::Error::msg("Git returned an invalid object ID"))
}

async fn git_output(bare: &Path, args: &[&str], limit: usize) -> laravel::Result<Vec<u8>> {
    git_releases::run(bare, args, limit)
        .await?
        .ok_or_else(|| laravel::Error::msg("Git could not read the selected source"))
}
