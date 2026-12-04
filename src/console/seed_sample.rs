use laravel::config::app::Environment;
use laravel::console::{Console, command};
use laravel::model::{create, joined};
use laravel::str;

use crate::models::{
    Organization, OrganizationMembership, OrganizationRole, Project, Repository, RepositoryKind, Role, User,
};
use crate::support::git;

/// Seed sample test users (approved members, an admin, pending accounts) and client/sub-organizations idempotently.
#[command("dev:seed-sample")]
pub async fn seed_sample(console: &mut Console) -> laravel::Result<()> {
    if laravel::config().app.env != Environment::Local {
        return Err(laravel::Error::msg(
            "Sample accounts can only be seeded in a local environment.",
        ));
    }

    let admin_role = Role::find_or_create_system(Role::ADMIN).await?;
    let member_role = Role::find_or_create_system(Role::MEMBER).await?;

    let sarah = ensure_user("Sarah", "Chen", "sarah@acme.test", Some(&member_role)).await?;
    let elena = ensure_user("Elena", "Rostova", "elena@acme.test", Some(&member_role)).await?;
    let marcus = ensure_user("Marcus", "Vance", "marcus@northstar.test", Some(&member_role)).await?;
    let nina = ensure_user("Nina", "Kowalski", "nina@northstar.test", Some(&member_role)).await?;
    let _alex = ensure_user("Alex", "Rivera", "alex@workspace.example.test", Some(&admin_role)).await?;

    // Pending accounts awaiting admin approval (no role assigned).
    let _jordan = ensure_user("Jordan", "Lee", "jordan@pending.test", None).await?;
    let _priya = ensure_user("Priya", "Patel", "priya@pending.test", None).await?;

    // Sample partner & client organizations that platform admins can support without directly belonging to them.
    let acme = ensure_org(
        None,
        "Acme Engineering",
        "acme-engineering",
        "Partner agency managing client platforms and API services.",
    )
    .await?;
    ensure_membership(&acme, &sarah, OrganizationRole::Owner).await?;

    let beta_client = ensure_org(
        Some(&acme),
        "Beta Client",
        "beta-client",
        "Client workspace managed under Acme Engineering.",
    )
    .await?;
    ensure_membership(&beta_client, &elena, OrganizationRole::Member).await?;

    let portal_project = ensure_project(
        &beta_client,
        "Client Portal",
        "client-portal",
        "Customer-facing Laravel Rust portal and shared domain crate.",
        &sarah,
    )
    .await?;
    ensure_repo(
        &beta_client,
        &portal_project,
        "portal-web",
        "portal-web",
        RepositoryKind::LaravelRustApp,
        "Customer web application built with Laravel for Rust.",
        &sarah,
    )
    .await?;
    ensure_repo(
        &beta_client,
        &portal_project,
        "portal-sdk",
        "portal-sdk",
        RepositoryKind::LaravelRustLibrary,
        "Shared types and billing helpers for Beta Client apps.",
        &sarah,
    )
    .await?;

    let northstar = ensure_org(
        None,
        "Northstar Labs",
        "northstar-labs",
        "Data pipelines and internal tooling managed by Northstar.",
    )
    .await?;
    ensure_membership(&northstar, &marcus, OrganizationRole::Owner).await?;
    ensure_membership(&northstar, &nina, OrganizationRole::Admin).await?;

    console.success("Seeded sample users (password: `password`), client orgs, and partner sub-organizations.");
    console.info("Approved members: sarah@acme.test, elena@acme.test, marcus@northstar.test, nina@northstar.test");
    console.info("Approved admin:   alex@workspace.example.test");
    console.info("Pending approval: jordan@pending.test, priya@pending.test");
    console.info("Namespaces:       /acme-engineering (Sarah), /acme-engineering/beta-client (Elena), /northstar-labs (Marcus/Nina)");

    Ok(())
}

async fn ensure_user(first_name: &str, last_name: &str, email: &str, role: Option<&Role>) -> laravel::Result<User> {
    if let Some(existing) = User::first_where(User::email.eq(email)).await? {
        return Ok(existing);
    }

    let user = if role.is_some() {
        create!(User {
            first_name,
            last_name,
            email,
            email_verified_at: laravel::now(),
            approved_at: laravel::now(),
            password: "password",
        })
        .await?
    } else {
        create!(User {
            first_name,
            last_name,
            email,
            email_verified_at: laravel::now(),
            password: "password",
        })
        .await?
    };

    if let Some(role) = role {
        user.roles().attach(role).await?;
    }

    Ok(user)
}

async fn ensure_org(
    parent: Option<&Organization>,
    name: &str,
    slug: &str,
    description: &str,
) -> laravel::Result<Organization> {
    let full_path = Organization::build_full_path(parent, slug);

    if let Some(existing) = Organization::find_by_full_path(&full_path).await? {
        return Ok(existing);
    }

    create!(Organization {
        parent_id: parent.map(|org| org.id),
        name,
        slug,
        full_path,
        description: Some(description.to_owned()),
    })
    .await
}

async fn ensure_membership(organization: &Organization, user: &User, role: OrganizationRole) -> laravel::Result<()> {
    if organization.direct_role_for(user).await?.is_none() {
        organization
            .members()
            .attach((user, joined!(OrganizationMembership { role })))
            .await?;
    }

    Ok(())
}

async fn ensure_project(
    organization: &Organization,
    name: &str,
    slug: &str,
    description: &str,
    author: &User,
) -> laravel::Result<Project> {
    if let Some(existing) = Project::find_in_organization(organization, slug).await? {
        return Ok(existing);
    }

    create!(Project {
        organization_id: organization.id,
        name,
        slug,
        description: Some(description.to_owned()),
        created_by: Some(author.id),
    })
    .await
}

async fn ensure_repo(
    organization: &Organization,
    project: &Project,
    name: &str,
    slug: &str,
    kind: RepositoryKind,
    description: &str,
    author: &User,
) -> laravel::Result<Repository> {
    let full_path = Repository::build_full_path(organization, slug);
    if let Some(existing) = Repository::find_by_full_path(&full_path).await? {
        return Ok(existing);
    }

    let repo = create!(Repository {
        organization_id: organization.id,
        project_id: project.id,
        name,
        slug,
        full_path: &full_path,
        kind,
        default_branch: "main",
        description: Some(description.to_owned()),
        storage_key: str::uuid7(),
        created_by: Some(author.id),
    })
    .await?;

    git::init_bare_repo(repo.storage_key, &repo.default_branch).await?;
    let author_name = author.name();
    git::seed_starter_commit(
        repo.storage_key,
        &repo.default_branch,
        &repo.name,
        &repo.slug,
        &repo.full_path,
        repo.kind,
        &author_name,
        &author.email,
    )
    .await?;

    Ok(repo)
}
