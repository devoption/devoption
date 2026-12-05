use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str;
use laravel::validation::invalid;
use serde::Serialize;

use crate::http::handlers::projects::{AncestorLink, organization_ancestors, repo_kind_options};
use crate::models::{Organization, OrganizationPolicy, Project, Repository, RepositoryKind, RepositoryPolicy, User};
use crate::support::git;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreRepository {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(max_length(80))]
    slug: Option<String>,
    #[serde(default)]
    kind: RepositoryKind,
    #[validate(max_length(120))]
    default_branch: Option<String>,
    #[validate(max_length(500))]
    description: Option<String>,
    #[serde(default)]
    initialize_template: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateRepository {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(max_length(80))]
    slug: Option<String>,
    #[validate(max_length(120))]
    default_branch: Option<String>,
    #[validate(max_length(500))]
    description: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteRepository {
    #[validate(required)]
    confirmation: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RepositoryDetail {
    id: u64,
    name: String,
    slug: String,
    full_path: String,
    kind: RepositoryKind,
    kind_label: &'static str,
    kind_short_label: &'static str,
    default_branch: String,
    description: Option<String>,
    ssh_clone_url: String,
    http_clone_url: String,
    organization_name: String,
    organization_full_path: String,
    project_name: String,
    project_slug: String,
    project_url: String,
    is_support_view: bool,
    can_manage: bool,
    can_push: bool,
    can_delete: bool,
    ancestors: Vec<AncestorLink>,
    created_at: String,
}

pub async fn create(actor: User, organization: Organization, project: Project) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::create, &project).await?;

    let ancestors = organization_ancestors(&organization).await?;

    Ok(inertia::render(
        "repositories/Create",
        props! {
            organization => serde_json::json!({
                "id": organization.id,
                "name": organization.name,
                "fullPath": organization.full_path,
            }),
            project => serde_json::json!({
                "id": project.id,
                "name": project.name,
                "slug": project.slug,
                "url": project.url(&organization),
            }),
            ancestors,
            repoKinds => repo_kind_options(),
        },
    ))
}

pub async fn store(
    actor: User,
    organization: Organization,
    project: Project,
    form: StoreRepository,
) -> laravel::Result<Redirect> {
    actor.authorize(RepositoryPolicy::create, &project).await?;

    let raw_slug = form.slug.as_deref().unwrap_or(&form.name);
    let slug = Repository::normalize_slug(raw_slug);

    if !Repository::is_valid_slug(&slug) {
        invalid!(slug => "Enter a valid repository slug (cannot end in .git).");
    }

    let full_path = Repository::build_full_path(&organization, &slug);
    if Organization::namespace_taken(&full_path, None, None).await? {
        invalid!(slug => "An organization or repository already exists at this path.");
    }

    let default_branch = form
        .default_branch
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("main")
        .to_owned();

    if !git::is_valid_branch_name(&default_branch) {
        invalid!(default_branch => "Enter a valid Git branch name.");
    }

    let name = form.name.trim().to_owned();
    let description = form
        .description
        .map(|value| value.trim().to_owned())
        .filter(|s| !s.is_empty());

    let repository = create!(Repository {
        organization_id: organization.id,
        project_id: project.id,
        name: &name,
        slug: &slug,
        full_path: &full_path,
        kind: form.kind,
        default_branch: &default_branch,
        description,
        storage_key: str::uuid7(),
        created_by: Some(actor.id),
    })
    .await?;

    git::init_bare_repo(repository.storage_key, &repository.default_branch).await?;
    if form.initialize_template {
        let author_name = actor.name();
        git::seed_starter_commit(
            repository.storage_key,
            &repository.default_branch,
            &repository.name,
            &repository.slug,
            &repository.full_path,
            repository.kind,
            &author_name,
            &actor.email,
        )
        .await?;
    }

    inertia::flash("toast", format!("Created repository {}.", repository.name))?;

    Ok(Redirect::to(repository.url()))
}

pub async fn show_tree(
    actor: User,
    repository: Repository,
    requested_ref: Option<&str>,
    subpath: &str,
    host: &str,
    origin: &str,
) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;

    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let branches = git::list_branches(repository.storage_key).await?;

    let active_ref = requested_ref
        .map(str::to_owned)
        .or_else(|| {
            if branches.iter().any(|b| b.name == repository.default_branch) {
                Some(repository.default_branch.clone())
            } else {
                branches.first().map(|b| b.name.clone())
            }
        })
        .unwrap_or_else(|| repository.default_branch.clone());

    let is_empty = branches.is_empty();
    let entries = if is_empty {
        Vec::new()
    } else {
        git::list_tree(repository.storage_key, &active_ref, subpath)
            .await?
            .or_abort(404)?
    };

    let latest_commit = if is_empty {
        None
    } else {
        git::list_commits(repository.storage_key, &active_ref, 1)
            .await?
            .into_iter()
            .next()
    };

    let readme = if !is_empty && subpath.is_empty() {
        let readme_entry = entries
            .iter()
            .find(|entry| entry.kind == "blob" && entry.name.eq_ignore_ascii_case("readme.md"));
        match readme_entry {
            Some(entry) => git::read_blob(repository.storage_key, &active_ref, &entry.path).await?,
            None => None,
        }
    } else {
        None
    };

    Ok(inertia::render(
        "repositories/Show",
        props! {
            repository => detail,
            branches,
            currentRef => active_ref,
            currentPath => subpath,
            isEmpty => is_empty,
            entries,
            blob => Option::<git::BlobView>::None,
            readme,
            latestCommit => latest_commit,
        },
    ))
}

pub async fn show_blob(
    actor: User,
    repository: Repository,
    git_ref: &str,
    file_path: &str,
    host: &str,
    origin: &str,
) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;

    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let branches = git::list_branches(repository.storage_key).await?;
    let blob = git::read_blob(repository.storage_key, git_ref, file_path)
        .await?
        .or_abort(404)?;

    let latest_commit = git::list_commits(repository.storage_key, git_ref, 1)
        .await?
        .into_iter()
        .next();

    Ok(inertia::render(
        "repositories/Show",
        props! {
            repository => detail,
            branches,
            currentRef => git_ref,
            currentPath => file_path,
            isEmpty => false,
            entries => Vec::<git::TreeEntry>::new(),
            blob => Some(blob),
            readme => Option::<git::BlobView>::None,
            latestCommit => latest_commit,
        },
    ))
}

pub async fn commits(
    actor: User,
    repository: Repository,
    requested_ref: Option<&str>,
    host: &str,
    origin: &str,
) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;

    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let branches = git::list_branches(repository.storage_key).await?;

    let active_ref = requested_ref
        .map(str::to_owned)
        .or_else(|| {
            if branches.iter().any(|b| b.name == repository.default_branch) {
                Some(repository.default_branch.clone())
            } else {
                branches.first().map(|b| b.name.clone())
            }
        })
        .unwrap_or_else(|| repository.default_branch.clone());

    let commits = if branches.is_empty() {
        Vec::new()
    } else {
        git::list_commits(repository.storage_key, &active_ref, 50).await?
    };

    Ok(inertia::render(
        "repositories/Commits",
        props! {
            repository => detail,
            branches,
            currentRef => active_ref,
            commits,
        },
    ))
}

pub async fn show_commit(
    actor: User,
    repository: Repository,
    sha: &str,
    host: &str,
    origin: &str,
) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    let commit = git::read_commit_diff(repository.storage_key, sha)
        .await?
        .or_abort(404)?;
    let detail = load_repository_detail(&actor, &repository, host, origin).await?;

    Ok(inertia::render(
        "repositories/Commit",
        props! { repository => detail, commit },
    ))
}

pub async fn edit(actor: User, repository: Repository, host: &str, origin: &str) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::update, &repository).await?;

    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let branches = git::list_branches(repository.storage_key).await?;

    Ok(inertia::render(
        "repositories/Settings",
        props! {
            repository => detail,
            branches,
        },
    ))
}

pub async fn update(actor: User, mut repository: Repository, form: UpdateRepository) -> laravel::Result<Redirect> {
    actor.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;

    let slug = match form.slug.as_deref() {
        Some(value) if !value.trim().is_empty() => Repository::normalize_slug(value),
        _ => repository.slug.clone(),
    };

    if !Repository::is_valid_slug(&slug) {
        invalid!(slug => "Enter a valid repository slug (cannot end in .git).");
    }

    let new_full_path = Repository::build_full_path(&organization, &slug);
    if new_full_path != repository.full_path
        && Organization::namespace_taken(&new_full_path, None, Some(repository.id)).await?
    {
        invalid!(slug => "An organization or repository already exists at this path.");
    }

    let default_branch = match form.default_branch.as_deref() {
        Some(value) if !value.trim().is_empty() => value.trim().to_owned(),
        _ => repository.default_branch.clone(),
    };

    if !git::is_valid_branch_name(&default_branch) {
        invalid!(default_branch => "Enter a valid Git branch name.");
    }

    let name = form.name.trim().to_owned();
    let description = form
        .description
        .map(|value| value.trim().to_owned())
        .filter(|s| !s.is_empty());

    let branch_changed = default_branch != repository.default_branch;

    update!(repository {
        name: &name,
        slug: &slug,
        full_path: &new_full_path,
        default_branch: &default_branch,
        description,
    })
    .await?;

    if branch_changed {
        let _ = git::set_default_branch(repository.storage_key, &repository.default_branch).await;
    }

    inertia::flash("toast", "Repository settings updated.")?;

    Ok(Redirect::to(repository.settings_url()))
}

pub async fn destroy(actor: User, repository: Repository, form: DeleteRepository) -> laravel::Result<Redirect> {
    actor.authorize(RepositoryPolicy::delete, &repository).await?;

    if form.confirmation.trim() != repository.full_path {
        invalid!(confirmation => "Type the repository path exactly to confirm deletion.");
    }

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let project = Project::find_or_fail(repository.project_id).await?;
    let redirect_url = project.url(&organization);
    let storage_key = repository.storage_key;
    let name = repository.name.clone();

    repository.delete().await?;
    let _ = git::delete_bare_repo(storage_key).await;

    inertia::flash("toast", format!("Deleted repository {name}."))?;

    Ok(Redirect::to(redirect_url))
}

pub(super) async fn load_repository_detail(
    actor: &User,
    repository: &Repository,
    host: &str,
    origin: &str,
) -> laravel::Result<RepositoryDetail> {
    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let project = Project::find_or_fail(repository.project_id).await?;

    let is_platform_admin = actor.is_admin().await?;
    let effective = organization.effective_role_for(actor).await?;
    let is_support_view = is_platform_admin && effective.is_none();
    let can_manage = actor.can(OrganizationPolicy::update, &organization).await?;
    let can_push = actor.can(RepositoryPolicy::push, repository).await?;
    let can_delete = actor.can(OrganizationPolicy::delete, &organization).await?;
    let ancestors = organization_ancestors(&organization).await?;

    Ok(RepositoryDetail {
        id: repository.id,
        name: repository.name.clone(),
        slug: repository.slug.clone(),
        full_path: repository.full_path.clone(),
        kind: repository.kind,
        kind_label: repository.kind.label(),
        kind_short_label: repository.kind.short_label(),
        default_branch: repository.default_branch.clone(),
        description: repository.description.clone(),
        ssh_clone_url: repository.ssh_clone_url(host),
        http_clone_url: repository.http_clone_url(origin),
        organization_name: organization.name.clone(),
        organization_full_path: organization.full_path.clone(),
        project_name: project.name.clone(),
        project_slug: project.slug.clone(),
        project_url: project.url(&organization),
        is_support_view,
        can_manage,
        can_push,
        can_delete,
        ancestors,
        created_at: repository.created_at.to_string(),
    })
}
