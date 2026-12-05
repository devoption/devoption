use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::http::handlers::{branches::require_deleted, repositories::load_repository_detail};
use crate::models::{MergeRequest, Repository, RepositoryPolicy, User};
use crate::support::git::{self, CompareBranches, branches};
use crate::support::git_releases;

const PAGE_SIZE: usize = 50;

#[laravel::input]
#[validate(authenticated)]
struct OpenMergeRequest {
    #[validate(required, max_length(120))]
    source_branch: String,
    #[validate(required, max_length(120))]
    target_branch: String,
    #[validate(required, max_length(160))]
    title: String,
    #[validate(max_length(8000))]
    description: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
struct DeleteSource {
    #[validate(required, max_length(64))]
    expected_sha: String,
}

#[laravel::query]
struct ListQuery {
    before: Option<u64>,
}

#[laravel::query]
struct CreateQuery {
    source: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: u64,
    title: String,
    source_branch: String,
    target_branch: String,
    status: String,
    created_at: String,
}

impl From<MergeRequest> for Summary {
    fn from(record: MergeRequest) -> Self {
        Self {
            id: record.id,
            title: record.title,
            source_branch: record.source_branch,
            target_branch: record.target_branch,
            status: record.status,
            created_at: record.created_at.to_string(),
        }
    }
}

pub async fn index(
    actor: User,
    repository: Repository,
    request: Request,
    host: &str,
    origin: &str,
) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let filters = request.query::<ListQuery>().await?;
    let mut query = MergeRequest::query().filter(MergeRequest::repository_id.eq(repository.id));
    if let Some(before) = filters.before {
        query = query.filter(MergeRequest::id.lt(before));
    }
    let mut records = query
        .order_by(MergeRequest::id.desc())
        .limit(PAGE_SIZE as u64 + 1)
        .get()
        .await?;
    let older = if records.len() > PAGE_SIZE {
        records.pop();
        records.last().map(|record| record.id)
    } else {
        None
    };
    let requests: Vec<_> = records.into_iter().map(Summary::from).collect();
    let can_open = actor.can(RepositoryPolicy::push, &repository).await?;
    Ok(inertia::render(
        "repositories/MergeRequests",
        props! { repository => detail, requests, older, canOpen => can_open },
    ))
}

pub async fn create(
    actor: User,
    repository: Repository,
    request: Request,
    host: &str,
    origin: &str,
) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::push, &repository).await?;
    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let branches: Vec<_> = git_releases::branch_heads(repository.storage_key)
        .await?
        .into_iter()
        .map(|branch| branch.name)
        .filter(|name| git::is_valid_branch_name(name))
        .collect();
    let preferred_source = request
        .query::<CreateQuery>()
        .await?
        .source
        .filter(|name| branches.contains(name));
    Ok(inertia::render(
        "repositories/NewMergeRequest",
        props! { repository => detail, branches, preferredSource => preferred_source },
    ))
}

pub async fn store(actor: User, repository: Repository, request: Request) -> laravel::Result<Redirect> {
    actor.authorize(RepositoryPolicy::push, &repository).await?;
    let form: OpenMergeRequest = request.validate().await?;
    if form.source_branch == form.target_branch {
        invalid!(source_branch => "Choose a source branch different from the target.");
    }
    match git::compare_branches(repository.storage_key, &form.source_branch, &form.target_branch).await? {
        CompareBranches::MissingSource => {
            invalid!(source_branch => "Select a pushed source branch in this repository.")
        }
        CompareBranches::MissingTarget => {
            invalid!(target_branch => "Select an existing target branch in this repository.")
        }
        CompareBranches::Unrelated => invalid!(source_branch => "These branches do not share any history."),
        CompareBranches::Ready(comparison) if comparison.base_sha == comparison.source_sha => {
            invalid!(source_branch => "The target already contains all commits from this source branch.")
        }
        CompareBranches::Ready(_) => (),
    }
    let record = create!(MergeRequest {
        repository_id: repository.id,
        source_branch: form.source_branch,
        target_branch: form.target_branch,
        title: form.title,
        description: form.description,
        author_id: Some(actor.id),
    })
    .await;
    let record = match record {
        Ok(record) => record,
        Err(error) if laravel::db::is_unique_violation(&error) => {
            invalid!(source_branch => "There is already an open merge request between these branches.")
        }
        Err(error) => return Err(error),
    };
    Ok(Redirect::to(format!(
        "{}/-/merge-requests/{}",
        repository.url(),
        record.id
    )))
}

pub async fn show(actor: User, repository: Repository, id: u64, host: &str, origin: &str) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    let record = MergeRequest::first_where(MergeRequest::repository_id.eq(repository.id) & MergeRequest::id.eq(id))
        .await?
        .or_abort(404)?;
    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let author = match record.author_id {
        Some(id) => User::find(id).await?.map(|user| user.name()),
        None => None,
    };
    let comparison =
        git::compare_branches(repository.storage_key, &record.source_branch, &record.target_branch).await?;
    let cleanup_sha = match &comparison {
        CompareBranches::Ready(comparison)
            if record.status == "open"
                && comparison.base_sha == comparison.source_sha
                && !branches::is_protected(&record.source_branch, &repository.default_branch)
                && actor.can(RepositoryPolicy::update, &repository).await? =>
        {
            Some(comparison.source_sha.clone())
        }
        _ => None,
    };
    let (changes, unavailable) = match comparison {
        CompareBranches::Ready(comparison) => {
            let patch = git::read_branch_patch(repository.storage_key, &comparison).await?;
            (
                Some(serde_json::json!({ "commits": comparison, "preview": patch })),
                None,
            )
        }
        CompareBranches::MissingSource if record.status == "merged" => {
            (None, Some("The merged source branch was deleted."))
        }
        CompareBranches::MissingSource => (None, Some("The source branch no longer exists.")),
        CompareBranches::MissingTarget => (None, Some("The target branch no longer exists.")),
        CompareBranches::Unrelated => (None, Some("These branches no longer share any history.")),
    };
    let description = record.description.clone();
    Ok(inertia::render(
        "repositories/MergeRequest",
        props! { repository => detail, mergeRequest => Summary::from(record), author, description, changes, unavailable, cleanupSha => cleanup_sha },
    ))
}

pub async fn delete_source(
    actor: User,
    repository: Repository,
    id: u64,
    request: Request,
) -> laravel::Result<Redirect> {
    actor.authorize(RepositoryPolicy::update, &repository).await?;
    let record = MergeRequest::first_where(MergeRequest::repository_id.eq(repository.id) & MergeRequest::id.eq(id))
        .await?
        .or_abort(404)?;
    let form: DeleteSource = request.validate().await?;
    if record.status != "open" {
        invalid!(expected_sha => "This request is no longer open.");
    }
    let deletion = branches::delete(
        repository.storage_key,
        &repository.default_branch,
        &record.source_branch,
        &form.expected_sha,
        Some(&record.target_branch),
    )
    .await?;
    require_deleted(deletion)?;
    update!(MergeRequest::query().filter(MergeRequest::id.eq(record.id)) { status: "merged" }).await?;
    inertia::flash("toast", format!("Deleted merged branch {}.", record.source_branch))?;
    Ok(Redirect::to(format!(
        "{}/-/merge-requests/{}",
        repository.url(),
        record.id
    )))
}
