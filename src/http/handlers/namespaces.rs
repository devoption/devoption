use crate::http::middleware::workspace_access;
use laravel::auth::Auth;
use laravel::http::Method;
use laravel::prelude::*;

use crate::http::handlers::{
    branches, git_http, merge_requests, organization_members, organizations, pipelines, project_targets, projects,
    release_deployments, releases, repositories, sessions,
};
use crate::models::{Organization, Project, Repository, User};

fn split_namespace(raw_path: &str) -> (&str, Option<&str>) {
    let trimmed = raw_path.trim_matches('/');
    match trimmed.split_once("/-/") {
        Some((target_path, action)) => (target_path.trim_matches('/'), Some(action.trim_matches('/'))),
        None => (trimmed, None),
    }
}

fn parse_member_id(action: &str) -> laravel::Result<u64> {
    let id_str = action.strip_prefix("members/").or_abort(404)?;
    id_str.parse::<u64>().ok().or_abort(404)
}

fn split_ref_and_path(rest: &str) -> (&str, &str) {
    match rest.split_once('/') {
        Some((git_ref, subpath)) => (git_ref, subpath.trim_matches('/')),
        None => (rest, ""),
    }
}

pub async fn handle(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let path = request.path().to_owned();
    if let Some(git_route) = git_http::match_git_http(request.method(), &path) {
        return git_http::handle(git_route, request).await;
    }

    let host = request.host().to_owned();
    let origin = request.origin().to_owned();
    let (target_path, action) = split_namespace(&path);
    let target_path = target_path.to_owned();
    let action = action.map(str::to_owned);

    if let Some(organization) = Organization::find_by_full_path(&target_path).await? {
        let Some(actor) = auth.user().await? else {
            return Ok(redirect!(sessions::create).into_response());
        };

        if let Some(redirect) = workspace_access(&actor, &request).await? {
            return Ok(redirect.into_response());
        }

        return dispatch_organization(actor, organization, action.as_deref(), request, &host, &origin).await;
    }

    if let Some(repository) = Repository::find_by_full_path(&target_path).await? {
        let Some(actor) = auth.user().await? else {
            return Ok(redirect!(sessions::create).into_response());
        };

        if let Some(redirect) = workspace_access(&actor, &request).await? {
            return Ok(redirect.into_response());
        }

        return dispatch_repository(actor, repository, action.as_deref(), request, &host, &origin).await;
    }

    laravel::abort!(404);
}

async fn dispatch_organization(
    actor: User,
    organization: Organization,
    action: Option<&str>,
    request: Request,
    host: &str,
    origin: &str,
) -> laravel::Result<Response> {
    let method = request.method().clone();

    match (method, action) {
        (Method::GET | Method::HEAD, None) => Ok(organizations::show(actor, organization).await?.into_response()),
        (Method::GET | Method::HEAD, Some("settings")) => {
            Ok(organizations::edit(actor, organization).await?.into_response())
        }
        (Method::GET | Method::HEAD, Some("new")) => {
            Ok(organizations::create_child(actor, organization).await?.into_response())
        }
        (Method::POST, Some("organizations")) => {
            let form = request.validate().await?;
            Ok(organizations::store_child(actor, organization, form)
                .await?
                .into_response())
        }
        (Method::POST, Some("members")) => {
            let form = request.validate().await?;
            Ok(organization_members::store(actor, organization, form)
                .await?
                .into_response())
        }
        (Method::PATCH, Some("settings")) => {
            let form = request.validate().await?;
            Ok(organizations::update(actor, organization, form).await?.into_response())
        }
        (Method::PATCH, Some(act)) if act.starts_with("members/") => {
            let user_id = parse_member_id(act)?;
            let target = User::find_or_fail(user_id).await?;
            let form = request.validate().await?;
            Ok(organization_members::update(actor, organization, target, form)
                .await?
                .into_response())
        }
        (Method::DELETE, Some("settings")) => {
            let form = request.validate().await?;
            Ok(organizations::destroy(actor, organization, form).await?.into_response())
        }
        (Method::DELETE, Some(act)) if act.starts_with("members/") => {
            let user_id = parse_member_id(act)?;
            let target = User::find_or_fail(user_id).await?;
            Ok(organization_members::destroy(actor, organization, target)
                .await?
                .into_response())
        }
        // Project routes under `/{org_full_path}/-/projects/...`
        (Method::GET | Method::HEAD, Some("projects/new")) => {
            Ok(projects::create(actor, organization).await?.into_response())
        }
        (Method::POST, Some("projects")) => {
            let form = request.validate().await?;
            Ok(projects::store(actor, organization, form).await?.into_response())
        }
        (method, Some(act)) if act.starts_with("projects/") => {
            let rest = act.strip_prefix("projects/").or_abort(404)?;
            dispatch_project(actor, organization, method, rest, request, host, origin).await
        }
        _ => laravel::abort!(404),
    }
}

async fn dispatch_project(
    actor: User,
    organization: Organization,
    method: Method,
    rest: &str,
    request: Request,
    host: &str,
    origin: &str,
) -> laravel::Result<Response> {
    let (project_slug, tail) = match rest.split_once('/') {
        Some((slug, tail)) => (slug, Some(tail.trim_matches('/'))),
        None => (rest, None),
    };

    let project = Project::find_in_organization(&organization, project_slug)
        .await?
        .or_abort(404)?;

    match (method, tail) {
        (Method::GET | Method::HEAD, None) => Ok(projects::show(actor, organization, project, host, origin)
            .await?
            .into_response()),
        (Method::GET | Method::HEAD, Some("settings")) => {
            Ok(projects::edit(actor, organization, project).await?.into_response())
        }
        (Method::GET | Method::HEAD, Some("deployment-targets")) => {
            Ok(project_targets::index(actor, organization, project)
                .await?
                .into_response())
        }
        (Method::PATCH, None | Some("settings")) => {
            let form = request.validate().await?;
            Ok(projects::update(actor, organization, project, form)
                .await?
                .into_response())
        }
        (Method::DELETE, None | Some("settings")) => {
            let form = request.validate().await?;
            Ok(projects::destroy(actor, organization, project, form)
                .await?
                .into_response())
        }
        (Method::GET | Method::HEAD, Some("repositories/new")) => {
            Ok(repositories::create(actor, organization, project)
                .await?
                .into_response())
        }
        (Method::POST, Some("repositories")) => {
            let form = request.validate().await?;
            Ok(repositories::store(actor, organization, project, form)
                .await?
                .into_response())
        }
        _ => laravel::abort!(404),
    }
}

async fn dispatch_repository(
    actor: User,
    repository: Repository,
    action: Option<&str>,
    request: Request,
    host: &str,
    origin: &str,
) -> laravel::Result<Response> {
    let method = request.method().clone();

    match (method, action) {
        (Method::GET | Method::HEAD, None) => Ok(repositories::show_tree(actor, repository, None, "", host, origin)
            .await?
            .into_response()),
        (Method::GET | Method::HEAD, Some("settings")) => Ok(repositories::edit(actor, repository, host, origin)
            .await?
            .into_response()),
        (Method::PATCH, Some("settings")) => {
            let form = request.validate().await?;
            Ok(repositories::update(actor, repository, form).await?.into_response())
        }
        (Method::DELETE, Some("settings")) => {
            let form = request.validate().await?;
            Ok(repositories::destroy(actor, repository, form).await?.into_response())
        }
        (Method::GET | Method::HEAD, Some("branches")) => {
            Ok(branches::index(actor, repository, host, origin).await?.into_response())
        }
        (Method::DELETE, Some("branches")) => Ok(branches::destroy(actor, repository, request).await?.into_response()),
        (Method::DELETE, Some(act)) if act.starts_with("merge-requests/") && act.ends_with("/source-branch") => {
            let id = act
                .strip_prefix("merge-requests/")
                .and_then(|act| act.strip_suffix("/source-branch"))
                .and_then(|id| id.parse().ok())
                .or_abort(404)?;
            Ok(merge_requests::delete_source(actor, repository, id, request)
                .await?
                .into_response())
        }
        (Method::GET | Method::HEAD, Some("merge-requests")) => {
            Ok(merge_requests::index(actor, repository, request, host, origin)
                .await?
                .into_response())
        }
        (Method::GET | Method::HEAD, Some("merge-requests/new")) => {
            Ok(merge_requests::create(actor, repository, request, host, origin)
                .await?
                .into_response())
        }
        (Method::POST, Some("merge-requests")) => {
            Ok(merge_requests::store(actor, repository, request).await?.into_response())
        }
        (Method::GET | Method::HEAD, Some(act)) if act.starts_with("merge-requests/") => {
            let id = act
                .strip_prefix("merge-requests/")
                .and_then(|id| id.parse().ok())
                .or_abort(404)?;
            Ok(merge_requests::show(actor, repository, id, host, origin)
                .await?
                .into_response())
        }
        (Method::GET | Method::HEAD, Some("tags")) => {
            Ok(releases::tags(actor, repository, host, origin).await?.into_response())
        }
        (Method::POST, Some("tags")) => Ok(releases::store_tag(actor, repository, request).await?.into_response()),
        (Method::GET | Method::HEAD, Some("pipelines")) => Ok(pipelines::index(actor, repository, None, host, origin)
            .await?
            .into_response()),
        (Method::GET, Some(act)) if act.starts_with("pipelines/") && act.ends_with("/progress") => {
            let id = act
                .strip_prefix("pipelines/")
                .and_then(|act| act.strip_suffix("/progress"))
                .and_then(|id| id.parse().ok())
                .or_abort(404)?;
            pipelines::progress(actor, repository, id, request).await
        }
        (Method::GET, Some(act)) if act.starts_with("pipelines/") && act.ends_with("/reports") => {
            let id = act
                .strip_prefix("pipelines/")
                .and_then(|path| path.strip_suffix("/reports"))
                .and_then(|id| id.parse().ok())
                .or_abort(404)?;
            pipelines::reports(actor, repository, id).await
        }
        (Method::GET | Method::HEAD, Some(act)) if act.starts_with("pipelines/") => {
            let id = act
                .strip_prefix("pipelines/")
                .and_then(|id| id.parse().ok())
                .or_abort(404)?;
            Ok(pipelines::index(actor, repository, Some(id), host, origin)
                .await?
                .into_response())
        }
        (Method::POST, Some(act)) if act.starts_with("pipelines/") && act.ends_with("/retry") => {
            let id = act
                .strip_prefix("pipelines/")
                .and_then(|act| act.strip_suffix("/retry"))
                .and_then(|id| id.parse().ok())
                .or_abort(404)?;
            Ok(pipelines::retry(actor, repository, id).await?.into_response())
        }
        (Method::GET | Method::HEAD, Some("artifacts")) => {
            Ok(pipelines::registry(actor, repository, request, host, origin)
                .await?
                .into_response())
        }
        (Method::GET | Method::HEAD, Some(act)) if act.starts_with("artifacts/") => {
            let id = act
                .strip_prefix("artifacts/")
                .and_then(|id| id.parse().ok())
                .or_abort(404)?;
            Ok(pipelines::download(actor, repository, id).await?.into_response())
        }
        (Method::GET | Method::HEAD, Some("releases")) => Ok(releases::index(actor, repository, request, host, origin)
            .await?
            .into_response()),
        (Method::POST, Some("releases")) => Ok(releases::store(actor, repository, request).await?.into_response()),
        (Method::POST, Some(act)) if act.starts_with("releases/") && act.ends_with("/deployments") => {
            let id = act
                .strip_prefix("releases/")
                .and_then(|tail| tail.strip_suffix("/deployments"))
                .and_then(|id| id.parse().ok())
                .or_abort(404)?;
            Ok(release_deployments::store(actor, repository, id, request)
                .await?
                .into_response())
        }
        (Method::GET | Method::HEAD, Some(act)) if act.starts_with("releases/") => {
            let id = act
                .strip_prefix("releases/")
                .and_then(|part| part.parse().ok())
                .or_abort(404)?;
            Ok(releases::show(actor, repository, id, request, host, origin)
                .await?
                .into_response())
        }
        (Method::GET | Method::HEAD, Some(act)) if act.starts_with("commit/") => {
            let sha = act.strip_prefix("commit/").or_abort(404)?;
            Ok(repositories::show_commit(actor, repository, sha, host, origin)
                .await?
                .into_response())
        }
        (Method::GET | Method::HEAD, Some("commits")) => {
            Ok(repositories::commits(actor, repository, None, host, origin)
                .await?
                .into_response())
        }
        (Method::GET | Method::HEAD, Some(act)) if act.starts_with("commits/") => {
            let git_ref = act.strip_prefix("commits/").or_abort(404)?;
            Ok(repositories::commits(actor, repository, Some(git_ref), host, origin)
                .await?
                .into_response())
        }
        (Method::GET | Method::HEAD, Some(act)) if act.starts_with("tree/") => {
            let rest = act.strip_prefix("tree/").or_abort(404)?;
            let (git_ref, subpath) = split_ref_and_path(rest);
            Ok(
                repositories::show_tree(actor, repository, Some(git_ref), subpath, host, origin)
                    .await?
                    .into_response(),
            )
        }
        (Method::GET | Method::HEAD, Some(act)) if act.starts_with("blob/") => {
            let rest = act.strip_prefix("blob/").or_abort(404)?;
            let (git_ref, file_path) = split_ref_and_path(rest);
            if file_path.is_empty() {
                laravel::abort!(404);
            }
            Ok(
                repositories::show_blob(actor, repository, git_ref, file_path, host, origin)
                    .await?
                    .into_response(),
            )
        }
        _ => laravel::abort!(404),
    }
}
