use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{AdminPolicy, Organization, OrganizationMembership, OrganizationRole, User};

#[laravel::query]
pub struct OrganizationFilters {
    #[default]
    search: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AdminOrganizationRow {
    id: u64,
    parent_id: Option<u64>,
    name: String,
    slug: String,
    full_path: String,
    initials: String,
    description: Option<String>,
    members_count: u64,
    children_count: u64,
    owners: Vec<String>,
    created_at: String,
}

pub async fn index(
    Authenticated(actor): Authenticated<User>,
    Query(filters): Query<OrganizationFilters>,
) -> laravel::Result<Page> {
    actor.authorize(AdminPolicy::view_dashboard, ()).await?;

    let search = filters.search.trim().to_owned();

    let mut query = Organization::query().order_by(Organization::full_path);
    if !search.is_empty() {
        query = query
            .filter(Organization::name.contains(search.as_str()) | Organization::full_path.contains(search.as_str()));
    }

    let loaded = query.get().await?;
    let mut organizations = Vec::with_capacity(loaded.len());

    for org in loaded {
        let members_count = org.members().query().count().await?;
        let children_count = Organization::query()
            .filter(Organization::parent_id.eq(org.id))
            .count()
            .await?;
        let owner_users = org
            .members()
            .query()
            .filter(OrganizationMembership::role.eq(OrganizationRole::Owner))
            .order_by(User::first_name)
            .get()
            .await?;

        let owners = owner_users.iter().map(User::name).collect();

        organizations.push(AdminOrganizationRow {
            id: org.id,
            parent_id: org.parent_id,
            initials: org.initials(),
            name: org.name,
            slug: org.slug,
            full_path: org.full_path,
            description: org.description,
            members_count,
            children_count,
            owners,
            created_at: org.created_at.to_string(),
        });
    }

    Ok(inertia::render(
        "admin/Organizations",
        props! {
            organizations,
            filters => serde_json::json!({ "search": search }),
        },
    ))
}
