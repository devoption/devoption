use laravel::http::File;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::repositories::load_repository_detail;
use crate::models::{
    PipelineArtifact, PipelinePromotion, PipelineReleaseCursor, PipelineRun, PipelineTemplate, Repository,
    RepositoryPolicy, User,
};
use crate::support::pipelines;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ArtifactLink {
    id: u64,
    role: String,
    filename: String,
    digest: String,
    bytes: i64,
}

pub(super) async fn artifacts_for(run: u64) -> laravel::Result<Vec<ArtifactLink>> {
    Ok(PipelineArtifact::query()
        .filter(PipelineArtifact::run_id.eq(run))
        .order_by(PipelineArtifact::id)
        .get()
        .await?
        .into_iter()
        .map(|record| ArtifactLink {
            id: record.id,
            role: record.role,
            filename: record.filename,
            digest: record.digest,
            bytes: record.byte_count,
        })
        .collect())
}

pub async fn index(
    actor: User,
    repository: Repository,
    selected: Option<u64>,
    host: &str,
    origin: &str,
) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let runs = PipelineRun::query()
        .filter(PipelineRun::repository_id.eq(repository.id))
        .order_by(PipelineRun::id.desc())
        .limit(50)
        .get()
        .await?;
    let template = PipelineTemplate::first_where(PipelineTemplate::kind.eq(repository.kind.key())).await?;
    let cursor = PipelineReleaseCursor::first_where(PipelineReleaseCursor::repository_id.eq(repository.id)).await?;
    let selected_run = match selected {
        Some(id) => Some(
            PipelineRun::first_where(PipelineRun::repository_id.eq(repository.id) & PipelineRun::id.eq(id))
                .await?
                .or_abort(404)?,
        ),
        None => None,
    };
    let selected_run = if let Some(run) = selected_run {
        let artifacts = artifacts_for(run.id).await?;
        let releases = PipelinePromotion::query()
            .filter(PipelinePromotion::run_id.eq(run.id) & PipelinePromotion::release_id.is_not_null())
            .order_by(PipelinePromotion::id.desc())
            .get()
            .await?
            .into_iter()
            .map(|row| serde_json::json!({"tag": row.tag_name, "releaseId": row.release_id}))
            .collect::<Vec<_>>();
        Some(serde_json::json!({
            "run": run_value(&run),
            "artifacts": artifacts,
            "releases": releases,
        }))
    } else {
        None
    };
    Ok(inertia::render(
        "repositories/Pipelines",
        props! {
            repository => detail,
            templateEnabled => template.is_some_and(|t| t.enabled),
            blockedReason => cursor.and_then(|state| state.blocked_reason),
            runs => runs.iter().map(run_value).collect::<Vec<_>>(),
            selected => selected_run,
        },
    ))
}

fn run_value(run: &PipelineRun) -> serde_json::Value {
    serde_json::json!({
        "id": run.id, "branch": run.branch, "commit": run.commit_sha, "tree": run.tree_sha,
        "status": run.status, "message": run.message, "templateRevision": run.template_revision,
        "updatedAt": run.updated_at.to_string(),
    })
}

pub async fn registry(actor: User, repository: Repository, host: &str, origin: &str) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let artifacts = laravel::db::query!(
        "SELECT a.id, a.run_id, a.filename, a.digest, a.byte_count, a.role,
           EXISTS(SELECT 1 FROM pipeline_promotions p WHERE p.run_id = a.run_id AND p.release_id IS NOT NULL) AS promoted
         FROM pipeline_artifacts a JOIN pipeline_runs r ON r.id = a.run_id
         WHERE r.repository_id = {repository.id} ORDER BY a.id DESC LIMIT 100"
    ).select_as::<RegistryEntry>().await?;
    Ok(inertia::render(
        "repositories/Artifacts",
        props! { repository => detail, artifacts },
    ))
}

#[derive(Serialize, laravel::db::FromRow)]
#[serde(rename_all = "camelCase")]
struct RegistryEntry {
    id: u64,
    run_id: u64,
    filename: String,
    role: String,
    digest: String,
    byte_count: i64,
    promoted: bool,
}

pub async fn download(actor: User, repository: Repository, id: u64) -> laravel::Result<Response> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    let artifact = PipelineArtifact::find(id).await?.or_abort(404)?;
    PipelineRun::first_where(PipelineRun::repository_id.eq(repository.id) & PipelineRun::id.eq(artifact.run_id))
        .await?
        .or_abort(404)?;
    let path = pipelines::registry::blob_path(&pipelines::root(), &artifact.digest)?;
    let meta = tokio::fs::symlink_metadata(&path).await.ok().or_abort(404)?;
    if !meta.is_file() || i64::try_from(meta.len()).ok() != Some(artifact.byte_count) {
        laravel::abort!(404);
    }
    Ok(File::download(path)
        .name(artifact.filename)
        .into_response()
        .with_header("cache-control", "private, no-store")
        .with_header("x-content-type-options", "nosniff"))
}

pub async fn retry(actor: User, repository: Repository, id: u64) -> laravel::Result<Redirect> {
    actor.authorize(RepositoryPolicy::update, &repository).await?;
    let run = PipelineRun::first_where(PipelineRun::repository_id.eq(repository.id) & PipelineRun::id.eq(id))
        .await?
        .or_abort(404)?;
    let template = PipelineTemplate::first_where(PipelineTemplate::kind.eq(repository.kind.key())).await?;
    if !template.is_some_and(|t| t.enabled && t.revision == run.template_revision) {
        inertia::flash("toast", "This run uses an inactive pipeline template.")?;
    } else if pipelines::retry(repository.id, id).await? {
        inertia::flash("toast", "Queued the pipeline again.")?;
    }
    Ok(Redirect::to(format!("{}/-/pipelines/{id}", repository.url())))
}
