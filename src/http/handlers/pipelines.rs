use std::collections::HashMap;

use laravel::http::File;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::repositories::load_repository_detail;
use crate::models::{
    PipelineArtifact, PipelinePromotion, PipelineReleaseCursor, PipelineRun, PipelineTemplate, Repository,
    RepositoryKind, RepositoryPolicy, User,
};
use crate::support::{cargo_registry, pipelines};

#[laravel::query]
struct ProgressQuery {
    job: Option<String>,
}

pub async fn progress(actor: User, repository: Repository, id: u64, request: Request) -> laravel::Result<Response> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    let run = PipelineRun::first_where(PipelineRun::repository_id.eq(repository.id) & PipelineRun::id.eq(id))
        .await?
        .or_abort(404)?;
    let filter = request.query::<ProgressQuery>().await?;
    let artifacts = artifacts_for_selection(&run).await?;
    let archived = artifacts.iter().find(|artifact| artifact.role == "log");
    let snapshot = pipelines::progress::snapshot(
        &pipelines::root(),
        repository.id,
        run.id,
        &run.status,
        archived.map(|artifact| artifact.digest.as_str()),
        filter.job.as_deref(),
    )
    .await?;
    Ok(Json(serde_json::json!({
        "selected": selected_run_value(&run, artifacts).await?,
        "progress": snapshot,
    }))
    .into_response()
    .with_header("cache-control", "private, no-store"))
}

pub async fn reports(actor: User, repository: Repository, id: u64) -> laravel::Result<Response> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    let run = PipelineRun::first_where(PipelineRun::repository_id.eq(repository.id) & PipelineRun::id.eq(id))
        .await?
        .or_abort(404)?;
    let artifacts = if matches!(run.status.as_str(), "queued" | "running") {
        Vec::new()
    } else {
        PipelineArtifact::query()
            .filter(PipelineArtifact::run_id.eq(run.id))
            .get()
            .await?
    };
    let reports = pipelines::reports::read(&pipelines::root(), &artifacts).await;
    Ok(Json(reports)
        .into_response()
        .with_header("cache-control", "private, no-store"))
}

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
        Some(selected_run_value(&run, artifacts_for_selection(&run).await?).await?)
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

async fn artifacts_for_selection(run: &PipelineRun) -> laravel::Result<Vec<ArtifactLink>> {
    // A retry shares the same run ID. Its archived reports belong to the previous attempt.
    if matches!(run.status.as_str(), "queued" | "running") {
        return Ok(Vec::new());
    }
    artifacts_for(run.id).await
}

async fn selected_run_value(run: &PipelineRun, artifacts: Vec<ArtifactLink>) -> laravel::Result<serde_json::Value> {
    let releases = PipelinePromotion::query()
        .filter(PipelinePromotion::run_id.eq(run.id) & PipelinePromotion::release_id.is_not_null())
        .order_by(PipelinePromotion::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|row| serde_json::json!({"tag": row.tag_name, "releaseId": row.release_id}))
        .collect::<Vec<_>>();
    Ok(serde_json::json!({ "run": run_value(run), "artifacts": artifacts, "releases": releases }))
}

fn run_value(run: &PipelineRun) -> serde_json::Value {
    serde_json::json!({
        "id": run.id, "branch": run.branch, "commit": run.commit_sha, "tree": run.tree_sha,
        "status": run.status, "message": run.message, "templateRevision": run.template_revision,
        "updatedAt": run.updated_at.to_string(),
    })
}

const REGISTRY_GROUPS_PER_PAGE: usize = 10;

#[laravel::query]
struct RegistryQuery {
    before_release: Option<i64>,
    before_run: Option<i64>,
}

#[derive(Serialize, laravel::db::FromRow)]
#[serde(rename_all = "camelCase")]
struct ReleasedVersion {
    release_id: u64,
    run_id: u64,
    tag: String,
}

#[derive(Serialize, laravel::db::FromRow)]
#[serde(rename_all = "camelCase")]
struct TestingRun {
    run_id: u64,
    branch: String,
    commit_sha: String,
}

#[derive(Serialize)]
struct ArtifactGroup<T> {
    #[serde(flatten)]
    header: T,
    artifacts: Vec<RegistryEntry>,
}

#[derive(Clone, Serialize, laravel::db::FromRow)]
#[serde(rename_all = "camelCase")]
struct RegistryEntry {
    id: u64,
    run_id: u64,
    filename: String,
    digest: String,
    crate_name: Option<String>,
    crate_version: Option<String>,
}

pub async fn registry(
    actor: User,
    repository: Repository,
    request: Request,
    host: &str,
    origin: &str,
) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let query = request.query::<RegistryQuery>().await?;
    let before_release = query.before_release.unwrap_or(i64::MAX);
    let before_run = query.before_run.unwrap_or(i64::MAX);
    let limit = REGISTRY_GROUPS_PER_PAGE as i64 + 1;

    let mut versions = laravel::db::query!(
        "SELECT rl.id AS release_id, p.run_id, rl.tag_name AS tag
         FROM repository_releases rl JOIN pipeline_promotions p ON p.release_id = rl.id
         JOIN pipeline_runs r ON r.id = p.run_id AND r.repository_id = rl.repository_id
         WHERE rl.repository_id = {repository.id} AND rl.id < {before_release}
         ORDER BY rl.id DESC LIMIT {limit}"
    )
    .select_as::<ReleasedVersion>()
    .await?;
    let older_release = next_cursor(&mut versions, |version| version.release_id);

    let mut runs = laravel::db::query!(
        "SELECT r.id AS run_id, r.branch, r.commit_sha FROM pipeline_runs r
         WHERE r.repository_id = {repository.id} AND r.id < {before_run}
         AND EXISTS (SELECT 1 FROM pipeline_artifacts a WHERE a.run_id = r.id)
         AND NOT EXISTS (SELECT 1 FROM pipeline_promotions p WHERE p.run_id = r.id AND p.release_id IS NOT NULL)
         ORDER BY r.id DESC LIMIT {limit}"
    )
    .select_as::<TestingRun>()
    .await?;
    let older_run = next_cursor(&mut runs, |run| run.run_id);
    let run_ids: Vec<_> = versions
        .iter()
        .map(|version| version.run_id)
        .chain(runs.iter().map(|run| run.run_id))
        .collect();

    let mut outputs: HashMap<u64, Vec<RegistryEntry>> = HashMap::new();
    if !run_ids.is_empty() {
        let artifacts = laravel::db::query!(
            "SELECT a.id, a.run_id, a.filename, a.digest, cp.name AS crate_name, cv.version AS crate_version
             FROM pipeline_artifacts a JOIN pipeline_runs r ON r.id = a.run_id
             LEFT JOIN cargo_versions cv ON cv.artifact_id = a.id AND cv.release_id IS NOT NULL
             LEFT JOIN cargo_packages cp ON cp.id = cv.cargo_package_id
             WHERE r.repository_id = {repository.id} AND a.run_id IN ({...run_ids})
             ORDER BY CASE WHEN a.role = 'package' THEN 0 ELSE 1 END, a.id"
        )
        .select_as::<RegistryEntry>()
        .await?;
        for artifact in artifacts {
            outputs.entry(artifact.run_id).or_default().push(artifact);
        }
    }

    let released: Vec<_> = versions
        .into_iter()
        .map(|version| ArtifactGroup {
            artifacts: outputs.get(&version.run_id).cloned().unwrap_or_default(),
            header: version,
        })
        .collect();
    let testing: Vec<_> = runs
        .into_iter()
        .map(|run| ArtifactGroup {
            artifacts: outputs.remove(&run.run_id).unwrap_or_default(),
            header: run,
        })
        .collect();
    let cargo_index = (repository.kind == RepositoryKind::LaravelRustLibrary)
        .then(|| cargo_registry::index_url(&laravel::config().app.url, repository.organization_id));
    Ok(inertia::render(
        "repositories/Artifacts",
        props! {
            repository => detail, released, testing, cargoIndex => cargo_index,
            olderRelease => older_release, olderRun => older_run,
            beforeRelease => query.before_release, beforeRun => query.before_run,
        },
    ))
}

fn next_cursor<T>(groups: &mut Vec<T>, id: impl FnOnce(&T) -> u64) -> Option<u64> {
    if groups.len() <= REGISTRY_GROUPS_PER_PAGE {
        return None;
    }
    groups.truncate(REGISTRY_GROUPS_PER_PAGE);
    groups.last().map(id)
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
