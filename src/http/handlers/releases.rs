use std::collections::HashMap;

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use crate::http::handlers::pipelines::artifacts_for;
use crate::http::handlers::release_deployments;
use crate::http::handlers::repositories::load_repository_detail;
use crate::models::{PipelinePromotion, Repository, RepositoryPolicy, RepositoryRelease, User};
use crate::support::git_releases::{self, Tag, TagCreation};

const RELEASES_PER_PAGE: usize = 50;

#[laravel::input]
#[validate(authenticated)]
struct CreateTag {
    #[validate(required, max_length(160))]
    tag_name: String,
    #[validate(required, max_length(160))]
    branch: String,
    #[validate(required, max_length(64))]
    commit_sha: String,
}

#[laravel::input]
#[validate(authenticated)]
struct PublishRelease {
    #[validate(required, max_length(160))]
    tag_name: String,
    #[validate(required, max_length(64))]
    tag_object_sha: String,
    #[validate(required, max_length(64))]
    commit_sha: String,
    #[validate(max_length(160))]
    title: Option<String>,
    #[validate(max_length(8000))]
    notes: Option<String>,
    #[validate(max_length(240))]
    docs_path: Option<String>,
}

#[laravel::query]
struct ReleaseFilters {
    before: Option<i64>,
    tag: Option<String>,
}

#[laravel::query]
struct DocumentFilter {
    doc: Option<String>,
}

#[derive(Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
struct ReleaseSummary {
    id: u64,
    tag_name: String,
    commit_sha: String,
    title: String,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct PublishedTag {
    id: u64,
    tag_name: String,
    tag_object_sha: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TagRow {
    #[serde(flatten)]
    tag: Tag,
    release_id: Option<u64>,
    moved_since_release: bool,
}

pub async fn tags(actor: User, repository: Repository, host: &str, origin: &str) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let (tags, more_tags) = git_releases::tags(repository.storage_key).await?;
    let tags = with_releases(repository.id, tags).await?;
    let branches = if actor.can(RepositoryPolicy::update, &repository).await? {
        git_releases::branch_heads(repository.storage_key).await?
    } else {
        Vec::new()
    };
    Ok(inertia::render(
        "repositories/Tags",
        props! { repository => detail, tags, branches, moreTags => more_tags },
    ))
}

pub async fn store_tag(actor: User, repository: Repository, request: Request) -> laravel::Result<Redirect> {
    actor.authorize(RepositoryPolicy::update, &repository).await?;
    let form: CreateTag = request.validate().await?;
    match git_releases::create_tag(repository.storage_key, &form.tag_name, &form.branch, &form.commit_sha).await? {
        TagCreation::Created => (),
        TagCreation::InvalidName => invalid!(tag_name => "Enter a valid Git tag name, such as v1.0.0."),
        TagCreation::BranchChanged => {
            invalid!(branch => "That branch changed or no longer exists. Refresh and select the commit again.")
        }
        TagCreation::AlreadyExists => invalid!(tag_name => "This tag already exists. Choose a new name."),
        TagCreation::RefConflict => {
            invalid!(tag_name => "Git could not create that tag. Check for a conflicting tag path and try again.")
        }
    }
    inertia::flash("toast", format!("Created tag {}.", form.tag_name))?;
    Ok(Redirect::to(format!("{}/-/tags", repository.url())))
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
    let filters = request.query::<ReleaseFilters>().await?;
    let before = filters.before.unwrap_or(i64::MAX);
    let limit = (RELEASES_PER_PAGE + 1) as i64;
    let mut releases = db::query!(
        "SELECT id, tag_name, commit_sha, title, created_at FROM repository_releases
         WHERE repository_id = {repository.id} AND id < {before} ORDER BY id DESC LIMIT {limit}"
    )
    .select_as::<ReleaseSummary>()
    .await?;
    let older = if releases.len() > RELEASES_PER_PAGE {
        releases.pop();
        releases.last().map(|row| row.id)
    } else {
        None
    };
    let mut available_tags = Vec::new();
    if actor.can(RepositoryPolicy::update, &repository).await? {
        let (mut tags, _) = git_releases::tags(repository.storage_key).await?;
        if let Some(name) = filters
            .tag
            .as_deref()
            .filter(|name| !tags.iter().any(|tag| tag.name == *name))
            && let Some((object_sha, commit_sha)) = git_releases::resolve_tag(repository.storage_key, name).await?
        {
            tags.push(Tag {
                name: name.to_owned(),
                annotated: object_sha != commit_sha,
                object_sha,
                commit_sha: Some(commit_sha),
            });
        }
        available_tags = with_releases(repository.id, tags)
            .await?
            .into_iter()
            .filter(|row| row.release_id.is_none() && row.tag.commit_sha.is_some())
            .map(|row| row.tag)
            .collect();
    }
    let selected_tag = filters
        .tag
        .filter(|name| available_tags.iter().any(|tag| tag.name == *name));
    Ok(inertia::render(
        "repositories/Releases",
        props! {
            repository => detail,
            releases,
            older,
            isOlderPage => filters.before.is_some(),
            availableTags => available_tags,
            selectedTag => selected_tag,
        },
    ))
}

pub async fn store(actor: User, repository: Repository, request: Request) -> laravel::Result<Redirect> {
    actor.authorize(RepositoryPolicy::update, &repository).await?;
    let form: PublishRelease = request.validate().await?;
    if PipelinePromotion::query()
        .filter(PipelinePromotion::repository_id.eq(repository.id) & PipelinePromotion::tag_name.eq(&form.tag_name))
        .exists()
        .await?
    {
        invalid!(tag_name => "This tag belongs to an automatic pipeline release.");
    }
    let Some((object_sha, commit_sha)) = git_releases::resolve_tag(repository.storage_key, &form.tag_name).await?
    else {
        invalid!(tag_name => "Select an existing tag that points to a commit.");
    };
    if object_sha != form.tag_object_sha || commit_sha != form.commit_sha {
        invalid!(tag_name => "The tag changed. Refresh to review its current commit before publishing.");
    }
    if RepositoryRelease::query()
        .filter(RepositoryRelease::repository_id.eq(repository.id) & RepositoryRelease::tag_name.eq(&form.tag_name))
        .exists()
        .await?
    {
        invalid!(tag_name => "A release already exists for this tag.");
    }

    let documentation = match form.docs_path.as_deref().map(str::trim).filter(|path| !path.is_empty()) {
        Some(path) => match git_releases::snapshot_docs(repository.storage_key, &commit_sha, path).await {
            Ok(docs) => Some(docs),
            Err(error) => invalid!(docs_path => error.to_string()),
        },
        None => None,
    };
    if documentation.is_some()
        && git_releases::resolve_tag(repository.storage_key, &form.tag_name)
            .await?
            .as_ref()
            != Some(&(object_sha.clone(), commit_sha.clone()))
    {
        invalid!(tag_name => "The tag changed. Refresh to review its current commit before publishing.");
    }

    let title = form
        .title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .unwrap_or(&form.tag_name);
    let release = match create!(RepositoryRelease {
        repository_id: repository.id,
        tag_name: &form.tag_name,
        tag_object_sha: object_sha,
        commit_sha,
        title,
        notes: form.notes.filter(|notes| !notes.trim().is_empty()),
        documentation,
        created_by: Some(actor.id),
    })
    .await
    {
        Ok(release) => release,
        Err(error) if db::is_unique_violation(&error) => invalid!(tag_name => "A release already exists for this tag."),
        Err(error) => return Err(error),
    };

    inertia::flash("toast", format!("Published release {}.", form.tag_name))?;
    Ok(Redirect::to(format!("{}/-/releases/{}", repository.url(), release.id)))
}

pub async fn show(
    actor: User,
    repository: Repository,
    id: u64,
    request: Request,
    host: &str,
    origin: &str,
) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    let release = RepositoryRelease::first_where(
        RepositoryRelease::repository_id.eq(repository.id) & RepositoryRelease::id.eq(id),
    )
    .await?
    .or_abort(404)?;
    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let filter = request.query::<DocumentFilter>().await?;
    let documentation = match (&release.documentation, filter.doc.as_deref()) {
        (Some(docs), requested) => {
            let selected = match requested {
                Some(path) => docs.files.iter().find(|file| file.path == path),
                None => ["README.md", "index.md"]
                    .iter()
                    .find_map(|name| {
                        let path = format!("{}/{name}", docs.source_path);
                        docs.files.iter().find(|file| file.path == path)
                    })
                    .or_else(|| docs.files.first()),
            }
            .or_abort(404)?;
            Some(serde_json::json!({
                "sourcePath": docs.source_path,
                "files": docs.files.iter().map(|doc| &doc.path).collect::<Vec<_>>(),
                "selected": selected,
            }))
        }
        (None, Some(_)) => laravel::abort!(404),
        (None, None) => None,
    };
    let promotion = PipelinePromotion::first_where(
        PipelinePromotion::release_id.eq(release.id) & PipelinePromotion::repository_id.eq(repository.id),
    )
    .await?;
    let promoted = if let Some(promotion) = promotion {
        Some(serde_json::json!({
            "runId": promotion.run_id,
            "artifacts": artifacts_for(promotion.run_id).await?,
        }))
    } else {
        None
    };
    let deployments = release_deployments::page(&actor, &repository, &release).await?;
    Ok(inertia::render(
        "repositories/Release",
        props! {
            repository => detail,
            deployments,
            release => serde_json::json!({
                "id": release.id,
                "tagName": release.tag_name,
                "tagObjectSha": release.tag_object_sha,
                "commitSha": release.commit_sha,
                "title": release.title,
                "notes": release.notes,
                "documentation": documentation,
                "promoted": promoted,
                "createdAt": release.created_at.to_string(),
            }),
        },
    )
    .with_header("cache-control", "private, no-store"))
}

async fn with_releases(repository_id: u64, tags: Vec<Tag>) -> laravel::Result<Vec<TagRow>> {
    if tags.is_empty() {
        return Ok(Vec::new());
    }
    let names: Vec<_> = tags.iter().map(|tag| tag.name.as_str()).collect();
    let published = db::query!(
        "SELECT id, tag_name, tag_object_sha FROM repository_releases
         WHERE repository_id = {repository_id} AND tag_name IN ({...names})"
    )
    .select_as::<PublishedTag>()
    .await?;
    let by_name: HashMap<_, _> = published.iter().map(|row| (row.tag_name.as_str(), row)).collect();
    Ok(tags
        .into_iter()
        .map(|tag| {
            let published = by_name.get(tag.name.as_str());
            TagRow {
                release_id: published.map(|release| release.id),
                moved_since_release: published.is_some_and(|release| release.tag_object_sha != tag.object_sha),
                tag,
            }
        })
        .collect())
}
