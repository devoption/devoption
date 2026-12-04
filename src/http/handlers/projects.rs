use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str::{self, Uuid};
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Organization, OrganizationPolicy, Project, ProjectPolicy, Repository, RepositoryKind, User};
use crate::support::git;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreProject {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(max_length(80))]
    slug: Option<String>,
    #[validate(max_length(500))]
    description: Option<String>,
    #[serde(default)]
    create_initial_repo: bool,
    #[validate(max_length(100))]
    repo_name: Option<String>,
    #[validate(max_length(80))]
    repo_slug: Option<String>,
    #[serde(default)]
    repo_kind: RepositoryKind,
    #[serde(default)]
    initialize_template: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProject {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(max_length(80))]
    slug: Option<String>,
    #[validate(max_length(500))]
    description: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteProject {
    #[validate(required)]
    confirmation: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AncestorLink {
    pub name: String,
    pub full_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoKindOption {
    pub value: RepositoryKind,
    pub label: &'static str,
    pub short_label: &'static str,
    pub description: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectRepositoryCard {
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
    branches_count: usize,
    latest_commit_sha: Option<String>,
    latest_commit_subject: Option<String>,
    created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectDetail {
    id: u64,
    name: String,
    slug: String,
    description: Option<String>,
    created_at: String,
    organization_name: String,
    organization_full_path: String,
    repositories_count: usize,
    is_support_view: bool,
    can_manage: bool,
    can_delete: bool,
    ancestors: Vec<AncestorLink>,
}

pub fn repo_kind_options() -> Vec<RepoKindOption> {
    [RepositoryKind::LaravelRustApp, RepositoryKind::LaravelRustLibrary]
        .into_iter()
        .map(|kind| RepoKindOption {
            value: kind,
            label: kind.label(),
            short_label: kind.short_label(),
            description: kind.description(),
        })
        .collect()
}

pub async fn organization_ancestors(organization: &Organization) -> laravel::Result<Vec<AncestorLink>> {
    let mut links: Vec<AncestorLink> = organization
        .ancestors()
        .await?
        .into_iter()
        .map(|org| AncestorLink {
            name: org.name,
            full_path: org.full_path,
        })
        .collect();

    links.push(AncestorLink {
        name: organization.name.clone(),
        full_path: organization.full_path.clone(),
    });

    Ok(links)
}

pub async fn create(actor: User, organization: Organization) -> laravel::Result<Page> {
    actor.authorize(ProjectPolicy::create, &organization).await?;

    let ancestors = organization_ancestors(&organization).await?;

    Ok(inertia::render(
        "projects/Create",
        props! {
            organization => serde_json::json!({
                "id": organization.id,
                "name": organization.name,
                "fullPath": organization.full_path,
            }),
            ancestors,
            repoKinds => repo_kind_options(),
        },
    ))
}

pub async fn store(actor: User, organization: Organization, form: StoreProject) -> laravel::Result<Redirect> {
    actor.authorize(ProjectPolicy::create, &organization).await?;

    let raw_slug = form.slug.as_deref().unwrap_or(&form.name);
    let slug = Project::normalize_slug(raw_slug);

    if !Project::is_valid_slug(&slug) {
        invalid!(slug => "Enter a valid project slug.");
    }

    if Project::find_in_organization(&organization, &slug).await?.is_some() {
        invalid!(slug => "A project with this slug already exists in this organization.");
    }

    let initial_repo_spec = if form.create_initial_repo {
        let repo_name = form
            .repo_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(form.name.trim())
            .to_owned();
        let raw_repo_slug = form
            .repo_slug
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&repo_name);
        let repo_slug = Repository::normalize_slug(raw_repo_slug);

        if !Repository::is_valid_slug(&repo_slug) {
            invalid!(repo_slug => "Enter a valid repository slug (cannot end in .git).");
        }

        let repo_full_path = Repository::build_full_path(&organization, &repo_slug);
        if Organization::namespace_taken(&repo_full_path, None, None).await? {
            invalid!(repo_slug => "An organization or repository already exists at this path.");
        }

        Some((repo_name, repo_slug, repo_full_path))
    } else {
        None
    };

    let name = form.name.trim().to_owned();
    let description = form
        .description
        .map(|value| value.trim().to_owned())
        .filter(|s| !s.is_empty());

    let (project, created_repo) = db::transaction(async |_| {
        let project = create!(Project {
            organization_id: organization.id,
            name: &name,
            slug: &slug,
            description,
            created_by: Some(actor.id),
        })
        .await?;

        let repo = if let Some((repo_name, repo_slug, repo_full_path)) = &initial_repo_spec {
            let repo = create!(Repository {
                organization_id: organization.id,
                project_id: project.id,
                name: repo_name,
                slug: repo_slug,
                full_path: repo_full_path,
                kind: form.repo_kind,
                default_branch: "main",
                storage_key: str::uuid7(),
                created_by: Some(actor.id),
            })
            .await?;

            Some(repo)
        } else {
            None
        };

        Ok((project, repo))
    })
    .await?;

    if let Some(repo) = created_repo {
        git::init_bare_repo(repo.storage_key, &repo.default_branch).await?;
        if form.initialize_template {
            let author_name = actor.name();
            git::seed_starter_commit(
                repo.storage_key,
                &repo.default_branch,
                &repo.name,
                &repo.slug,
                &repo.full_path,
                repo.kind,
                &author_name,
                &actor.email,
            )
            .await?;
        }
    }

    inertia::flash("toast", format!("Created project {}.", project.name))?;

    Ok(Redirect::to(project.url(&organization)))
}

pub async fn show(
    actor: User,
    organization: Organization,
    project: Project,
    host: &str,
    origin: &str,
) -> laravel::Result<Page> {
    actor.authorize(ProjectPolicy::view, &project).await?;

    let (detail, repositories) = load_project_view(&actor, &organization, &project, host, origin).await?;

    Ok(inertia::render(
        "projects/Show",
        props! {
            project => detail,
            repositories,
        },
    ))
}

pub async fn edit(actor: User, organization: Organization, project: Project) -> laravel::Result<Page> {
    actor.authorize(ProjectPolicy::update, &project).await?;

    let (detail, _repos) = load_project_view(&actor, &organization, &project, "lab.test", "https://lab.test").await?;

    Ok(inertia::render(
        "projects/Settings",
        props! {
            project => detail,
        },
    ))
}

pub async fn update(
    actor: User,
    organization: Organization,
    mut project: Project,
    form: UpdateProject,
) -> laravel::Result<Redirect> {
    actor.authorize(ProjectPolicy::update, &project).await?;

    let slug = match form.slug.as_deref() {
        Some(value) if !value.trim().is_empty() => Project::normalize_slug(value),
        _ => project.slug.clone(),
    };

    if !Project::is_valid_slug(&slug) {
        invalid!(slug => "Enter a valid project slug.");
    }

    if slug != project.slug && Project::find_in_organization(&organization, &slug).await?.is_some() {
        invalid!(slug => "A project with this slug already exists in this organization.");
    }

    let name = form.name.trim().to_owned();
    let description = form
        .description
        .map(|value| value.trim().to_owned())
        .filter(|s| !s.is_empty());

    update!(project {
        name: &name,
        slug: &slug,
        description,
    })
    .await?;

    inertia::flash("toast", "Project settings updated.")?;

    Ok(Redirect::to(project.settings_url(&organization)))
}

pub async fn destroy(
    actor: User,
    organization: Organization,
    project: Project,
    form: DeleteProject,
) -> laravel::Result<Redirect> {
    actor.authorize(ProjectPolicy::delete, &project).await?;

    if form.confirmation.trim() != project.slug {
        invalid!(confirmation => "Type the project slug exactly to confirm deletion.");
    }

    let storage_keys: Vec<Uuid> = Repository::query()
        .filter(Repository::project_id.eq(project.id))
        .pluck(Repository::storage_key)
        .await?;

    let name = project.name.clone();
    project.delete().await?;

    for key in storage_keys {
        let _ = git::delete_bare_repo(key).await;
    }

    inertia::flash("toast", format!("Deleted project {name}."))?;

    Ok(Redirect::to(organization.url()))
}

async fn load_project_view(
    actor: &User,
    organization: &Organization,
    project: &Project,
    host: &str,
    origin: &str,
) -> laravel::Result<(ProjectDetail, Vec<ProjectRepositoryCard>)> {
    let is_platform_admin = actor.is_admin().await?;
    let effective = organization.effective_role_for(actor).await?;
    let is_support_view = is_platform_admin && effective.is_none();
    let can_manage = actor.can(OrganizationPolicy::update, organization).await?;
    let can_delete = actor.can(OrganizationPolicy::delete, organization).await?;
    let ancestors = organization_ancestors(organization).await?;

    let loaded_repos = Repository::query()
        .filter(Repository::project_id.eq(project.id))
        .order_by(Repository::name)
        .get()
        .await?;

    let mut repositories = Vec::with_capacity(loaded_repos.len());
    for repo in loaded_repos {
        let branches = git::list_branches(repo.storage_key).await.unwrap_or_default();
        let active_branch = branches
            .iter()
            .find(|b| b.name == repo.default_branch)
            .or_else(|| branches.first());

        repositories.push(ProjectRepositoryCard {
            id: repo.id,
            ssh_clone_url: repo.ssh_clone_url(host),
            http_clone_url: repo.http_clone_url(origin),
            name: repo.name,
            slug: repo.slug,
            full_path: repo.full_path,
            kind: repo.kind,
            kind_label: repo.kind.label(),
            kind_short_label: repo.kind.short_label(),
            default_branch: repo.default_branch,
            description: repo.description,
            branches_count: branches.len(),
            latest_commit_sha: active_branch.map(|b| b.short_sha.clone()),
            latest_commit_subject: active_branch.map(|b| b.subject.clone()),
            created_at: repo.created_at.to_string(),
        });
    }

    let detail = ProjectDetail {
        id: project.id,
        name: project.name.clone(),
        slug: project.slug.clone(),
        description: project.description.clone(),
        created_at: project.created_at.to_string(),
        organization_name: organization.name.clone(),
        organization_full_path: organization.full_path.clone(),
        repositories_count: repositories.len(),
        is_support_view,
        can_manage,
        can_delete,
        ancestors,
    };

    Ok((detail, repositories))
}
