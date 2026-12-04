use std::collections::HashSet;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, joined, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;
use serde::Serialize;

use crate::http::handlers::dashboard;
use crate::models::{
    Organization, OrganizationMembership, OrganizationPolicy, OrganizationRole, Project, Repository, RepositoryKind,
    User,
};
use crate::support::git;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreOrganization {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(max_length(80))]
    slug: Option<String>,
    #[validate(max_length(500))]
    description: Option<String>,
    owner_id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateOrganization {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(max_length(80))]
    slug: Option<String>,
    #[validate(max_length(500))]
    description: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteOrganization {
    #[validate(required)]
    confirmation: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OwnerOption {
    id: u64,
    name: String,
    email: String,
    is_self: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AncestorSummary {
    id: u64,
    name: String,
    slug: String,
    full_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChildOrganizationRow {
    id: u64,
    name: String,
    slug: String,
    full_path: String,
    initials: String,
    description: Option<String>,
    members_count: u64,
    children_count: u64,
    created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OrgProjectRepoChip {
    id: u64,
    name: String,
    full_path: String,
    kind: RepositoryKind,
    kind_short_label: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OrgProjectRow {
    id: u64,
    name: String,
    slug: String,
    url: String,
    description: Option<String>,
    repositories_count: usize,
    repositories: Vec<OrgProjectRepoChip>,
    created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OrganizationDetail {
    id: u64,
    parent_id: Option<u64>,
    parent_full_path: Option<String>,
    name: String,
    slug: String,
    full_path: String,
    initials: String,
    description: Option<String>,
    created_at: String,
    members_count: usize,
    owners_count: usize,
    projects_count: usize,
    children_count: usize,
    descendants_count: u64,
    current_role: Option<OrganizationRole>,
    current_role_label: Option<&'static str>,
    is_member: bool,
    is_inherited_role: bool,
    is_support_view: bool,
    can_manage: bool,
    can_create_child: bool,
    can_assign_owner: bool,
    can_delete: bool,
    ancestors: Vec<AncestorSummary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OrganizationMemberRow {
    id: u64,
    name: String,
    initials: String,
    email: String,
    avatar_url: Option<String>,
    role: OrganizationRole,
    role_label: &'static str,
    is_self: bool,
    is_inherited: bool,
    inherited_from: Option<String>,
    joined_at: String,
}

pub async fn create_root(Authenticated(actor): Authenticated<User>) -> laravel::Result<Page> {
    actor.authorize(OrganizationPolicy::create_root, ()).await?;

    let owner_options = load_owner_options(actor.id).await?;

    Ok(inertia::render(
        "organizations/Create",
        props! {
            ownerOptions => owner_options,
            parent => Option::<AncestorSummary>::None,
            ancestors => Vec::<AncestorSummary>::new(),
        },
    ))
}

pub async fn create_child(actor: User, parent: Organization) -> laravel::Result<Page> {
    actor.authorize(OrganizationPolicy::create_child, &parent).await?;

    let owner_options = load_owner_options(actor.id).await?;
    let mut ancestors: Vec<AncestorSummary> = parent
        .ancestors()
        .await?
        .into_iter()
        .map(|org| AncestorSummary {
            id: org.id,
            name: org.name,
            slug: org.slug,
            full_path: org.full_path,
        })
        .collect();

    let parent_summary = AncestorSummary {
        id: parent.id,
        name: parent.name,
        slug: parent.slug,
        full_path: parent.full_path,
    };
    ancestors.push(AncestorSummary {
        id: parent_summary.id,
        name: parent_summary.name.clone(),
        slug: parent_summary.slug.clone(),
        full_path: parent_summary.full_path.clone(),
    });

    Ok(inertia::render(
        "organizations/Create",
        props! {
            ownerOptions => owner_options,
            parent => Some(parent_summary),
            ancestors,
        },
    ))
}

pub async fn store_root(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<StoreOrganization>,
) -> laravel::Result<Redirect> {
    actor.authorize(OrganizationPolicy::create_root, ()).await?;

    store_organization(&actor, None, form).await
}

pub async fn store_child(actor: User, parent: Organization, form: StoreOrganization) -> laravel::Result<Redirect> {
    actor.authorize(OrganizationPolicy::create_child, &parent).await?;

    if parent.depth().await? + 1 >= Organization::MAX_DEPTH {
        invalid!(name => "Maximum organization nesting depth reached.");
    }

    store_organization(&actor, Some(&parent), form).await
}

async fn store_organization(
    actor: &User,
    parent: Option<&Organization>,
    form: StoreOrganization,
) -> laravel::Result<Redirect> {
    let raw_slug = form.slug.as_deref().unwrap_or(&form.name);
    let slug = Organization::normalize_slug(raw_slug);
    let is_root = parent.is_none();

    if !Organization::is_valid_slug(&slug) {
        invalid!(slug => "Enter a valid URL slug (letters, numbers, hyphens, underscores, or interior dots; cannot end in .git).");
    }

    if Organization::is_reserved_slug(&slug, is_root) {
        invalid!(slug => "This slug is reserved. Please choose another.");
    }

    let full_path = Organization::build_full_path(parent, &slug);

    if Organization::namespace_taken(&full_path, None, None).await? {
        invalid!(slug => "An organization or repository already exists at this path.");
    }

    let initial_owner = match form.owner_id {
        Some(owner_id) => {
            let Some(user) = User::find(owner_id).await? else {
                invalid!(owner_id => "The selected owner does not exist.");
            };

            if !user.has_access().await? {
                invalid!(owner_id => "The selected owner must be an approved user.");
            }

            Some(user)
        }
        None => None,
    };

    let name = form.name.trim().to_owned();
    let description = form
        .description
        .map(|value| value.trim().to_owned())
        .filter(|s| !s.is_empty());
    let parent_id = parent.map(|org| org.id);

    let organization = db::transaction(async |_| {
        let organization = create!(Organization {
            parent_id,
            name: &name,
            slug: &slug,
            full_path: &full_path,
            description,
            created_by: Some(actor.id),
        })
        .await?;

        if let Some(owner) = &initial_owner {
            organization
                .members()
                .attach((
                    owner,
                    joined!(OrganizationMembership {
                        role: OrganizationRole::Owner,
                    }),
                ))
                .await?;
        }

        Ok(organization)
    })
    .await?;

    inertia::flash("toast", format!("Created organization {}.", organization.name))?;

    Ok(Redirect::to(organization.url()))
}

pub async fn show(actor: User, organization: Organization) -> laravel::Result<Page> {
    actor.authorize(OrganizationPolicy::view, &organization).await?;

    let (detail, members, children, projects) = load_organization_view(&actor, &organization).await?;

    Ok(inertia::render(
        "organizations/Show",
        props! {
            organization => detail,
            members,
            children,
            projects,
        },
    ))
}

pub async fn edit(actor: User, organization: Organization) -> laravel::Result<Page> {
    actor.authorize(OrganizationPolicy::update, &organization).await?;

    let (detail, members, _children, _projects) = load_organization_view(&actor, &organization).await?;

    Ok(inertia::render(
        "organizations/Settings",
        props! {
            organization => detail,
            members,
        },
    ))
}

pub async fn update(
    actor: User,
    mut organization: Organization,
    form: UpdateOrganization,
) -> laravel::Result<Redirect> {
    actor.authorize(OrganizationPolicy::update, &organization).await?;

    let is_root = organization.parent_id.is_none();
    let parent = match organization.parent_id {
        Some(parent_id) => Organization::find(parent_id).await?,
        None => None,
    };

    let slug = match form.slug.as_deref() {
        Some(value) if !value.trim().is_empty() => Organization::normalize_slug(value),
        _ => organization.slug.clone(),
    };

    if !Organization::is_valid_slug(&slug) {
        invalid!(slug => "Enter a valid URL slug (letters, numbers, hyphens, underscores, or interior dots; cannot end in .git).");
    }

    if Organization::is_reserved_slug(&slug, is_root) {
        invalid!(slug => "This slug is reserved. Please choose another.");
    }

    let new_full_path = Organization::build_full_path(parent.as_ref(), &slug);
    let old_full_path = organization.full_path.clone();

    if new_full_path != old_full_path
        && Organization::namespace_taken(&new_full_path, Some(organization.id), None).await?
    {
        invalid!(slug => "An organization or repository already exists at this path.");
    }

    let name = form.name.trim().to_owned();
    let description = form
        .description
        .map(|value| value.trim().to_owned())
        .filter(|s| !s.is_empty());

    db::transaction(async |_| {
        update!(organization {
            name: &name,
            slug: &slug,
            full_path: &new_full_path,
            description,
        })
        .await?;

        if new_full_path != old_full_path {
            Organization::rewrite_descendant_paths(&old_full_path, &new_full_path).await?;
        }

        Ok(())
    })
    .await?;

    inertia::flash("toast", "Organization settings updated.")?;

    Ok(Redirect::to(organization.settings_url()))
}

pub async fn destroy(actor: User, organization: Organization, form: DeleteOrganization) -> laravel::Result<Redirect> {
    actor.authorize(OrganizationPolicy::delete, &organization).await?;

    if form.confirmation.trim() != organization.full_path {
        invalid!(confirmation => "Type the organization path exactly to confirm deletion.");
    }

    let name = organization.name.clone();
    let redirect_target = match organization.parent_id {
        Some(parent_id) => Organization::find(parent_id)
            .await?
            .map(|parent| parent.url())
            .unwrap_or_else(|| "/dashboard".to_owned()),
        None => "/dashboard".to_owned(),
    };

    let prefix = format!("{}/", organization.full_path);
    let storage_keys = Repository::query()
        .filter(Repository::organization_id.eq(organization.id) | Repository::full_path.starts_with(&prefix))
        .pluck(Repository::storage_key)
        .await?;

    organization.delete().await?;

    for key in storage_keys {
        let _ = git::delete_bare_repo(key).await;
    }

    inertia::flash("toast", format!("Deleted organization {name}."))?;

    if redirect_target == "/dashboard" {
        Ok(redirect!(dashboard::show))
    } else {
        Ok(Redirect::to(redirect_target))
    }
}

async fn load_owner_options(actor_id: u64) -> laravel::Result<Vec<OwnerOption>> {
    let approved_users = User::query()
        .filter(User::approved_at.is_not_null())
        .has(User::roles)
        .order_by(User::first_name)
        .order_by(User::last_name)
        .get()
        .await?;

    Ok(approved_users
        .into_iter()
        .map(|user| OwnerOption {
            id: user.id,
            name: user.name(),
            email: user.email,
            is_self: user.id == actor_id,
        })
        .collect())
}

async fn load_organization_view(
    actor: &User,
    organization: &Organization,
) -> laravel::Result<(
    OrganizationDetail,
    Vec<OrganizationMemberRow>,
    Vec<ChildOrganizationRow>,
    Vec<OrgProjectRow>,
)> {
    let is_platform_admin = actor.is_admin().await?;
    let effective = organization.effective_role_for(actor).await?;
    let (current_role, is_inherited_role) = match effective {
        Some((role, inherited)) => (Some(role), inherited),
        None => (None, false),
    };
    let is_member = current_role.is_some();
    let is_support_view = is_platform_admin && !is_member;
    let can_manage = is_platform_admin || current_role.is_some_and(OrganizationRole::can_manage);
    let can_assign_owner = is_platform_admin || current_role.is_some_and(OrganizationRole::is_owner);
    let can_delete = can_assign_owner;

    let ancestor_models = organization.ancestors().await?;
    let parent_full_path = ancestor_models.last().map(|parent| parent.full_path.clone());
    let can_create_child = can_manage && ancestor_models.len() + 1 < Organization::MAX_DEPTH;

    let ancestors: Vec<AncestorSummary> = ancestor_models
        .iter()
        .map(|org| AncestorSummary {
            id: org.id,
            name: org.name.clone(),
            slug: org.slug.clone(),
            full_path: org.full_path.clone(),
        })
        .collect();

    let disk = storage::disk("public")?;

    let mut direct_members = organization
        .members()
        .joined()
        .query(|users| users.order_by(User::first_name).order_by(User::last_name))
        .get()
        .await?;

    direct_members.sort_by_key(|member| match member.join.role {
        OrganizationRole::Owner => 0u8,
        OrganizationRole::Admin => 1u8,
        OrganizationRole::Member => 2u8,
    });

    let owners_count = direct_members
        .iter()
        .filter(|member| member.join.role == OrganizationRole::Owner)
        .count();

    let mut seen_member_ids = HashSet::new();
    let mut members = Vec::with_capacity(direct_members.len());
    for member in direct_members {
        seen_member_ids.insert(member.id);
        let avatar_url = match &member.avatar_path {
            Some(path) => Some(disk.url(path).await?),
            None => None,
        };

        members.push(OrganizationMemberRow {
            id: member.id,
            name: member.name(),
            initials: member.initials(),
            email: member.email.clone(),
            avatar_url,
            role: member.join.role,
            role_label: member.join.role.label(),
            is_self: member.id == actor.id,
            is_inherited: false,
            inherited_from: None,
            joined_at: member.join.created_at.to_string(),
        });
    }

    // Include inherited members from ancestor organizations (nearest ancestor wins if duplicated).
    for ancestor in ancestor_models.iter().rev() {
        let ancestor_members = ancestor
            .members()
            .joined()
            .query(|users| users.order_by(User::first_name).order_by(User::last_name))
            .get()
            .await?;

        for member in ancestor_members {
            if !seen_member_ids.insert(member.id) {
                continue;
            }
            let avatar_url = match &member.avatar_path {
                Some(path) => Some(disk.url(path).await?),
                None => None,
            };

            members.push(OrganizationMemberRow {
                id: member.id,
                name: member.name(),
                initials: member.initials(),
                email: member.email.clone(),
                avatar_url,
                role: member.join.role,
                role_label: member.join.role.label(),
                is_self: member.id == actor.id,
                is_inherited: true,
                inherited_from: Some(ancestor.name.clone()),
                joined_at: member.join.created_at.to_string(),
            });
        }
    }

    let child_models = organization.children().await?;
    let mut children = Vec::with_capacity(child_models.len());
    for child in child_models {
        let child_members_count = child.members().query().count().await?;
        let child_children_count = Organization::query()
            .filter(Organization::parent_id.eq(child.id))
            .count()
            .await?;

        children.push(ChildOrganizationRow {
            id: child.id,
            initials: child.initials(),
            name: child.name,
            slug: child.slug,
            full_path: child.full_path,
            description: child.description,
            members_count: child_members_count,
            children_count: child_children_count,
            created_at: child.created_at.to_string(),
        });
    }

    let loaded_projects = Project::query()
        .filter(Project::organization_id.eq(organization.id))
        .order_by(Project::name)
        .get()
        .await?;

    let mut projects = Vec::with_capacity(loaded_projects.len());
    for project in loaded_projects {
        let project_repos = Repository::query()
            .filter(Repository::project_id.eq(project.id))
            .order_by(Repository::name)
            .get()
            .await?;

        let repo_chips: Vec<OrgProjectRepoChip> = project_repos
            .into_iter()
            .map(|repo| OrgProjectRepoChip {
                id: repo.id,
                name: repo.name,
                full_path: repo.full_path,
                kind: repo.kind,
                kind_short_label: repo.kind.short_label(),
            })
            .collect();

        projects.push(OrgProjectRow {
            id: project.id,
            url: project.url(organization),
            name: project.name,
            slug: project.slug,
            description: project.description,
            repositories_count: repo_chips.len(),
            repositories: repo_chips,
            created_at: project.created_at.to_string(),
        });
    }

    let descendants_count = organization.descendants_count().await?;

    let detail = OrganizationDetail {
        id: organization.id,
        parent_id: organization.parent_id,
        parent_full_path,
        initials: organization.initials(),
        name: organization.name.clone(),
        slug: organization.slug.clone(),
        full_path: organization.full_path.clone(),
        description: organization.description.clone(),
        created_at: organization.created_at.to_string(),
        members_count: members.len(),
        owners_count,
        projects_count: projects.len(),
        children_count: children.len(),
        descendants_count,
        current_role,
        current_role_label: current_role.map(OrganizationRole::label),
        is_member,
        is_inherited_role,
        is_support_view,
        can_manage,
        can_create_child,
        can_assign_owner,
        can_delete,
        ancestors,
    };

    Ok((detail, members, children, projects))
}
