use std::collections::{BTreeMap, HashMap};

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::models::{Organization, OrganizationRole, User};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceOrganization {
    id: u64,
    parent_id: Option<u64>,
    name: String,
    slug: String,
    full_path: String,
    initials: String,
    description: Option<String>,
    role: Option<OrganizationRole>,
    role_label: Option<&'static str>,
    is_member: bool,
    is_inherited: bool,
    can_manage: bool,
    members_count: u64,
    children_count: u64,
    created_at: String,
}

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let is_platform_admin = user.is_admin().await?;

    let joined_orgs = user
        .organizations()
        .joined()
        .query(|orgs| orgs.order_by(Organization::full_path))
        .get()
        .await?;

    let direct_roles: HashMap<u64, OrganizationRole> = joined_orgs.iter().map(|org| (org.id, org.join.role)).collect();

    let all_orgs = if is_platform_admin {
        Organization::query().order_by(Organization::full_path).get().await?
    } else {
        // Collect directly joined organizations plus all descendants of those organizations.
        let mut by_id: BTreeMap<u64, Organization> = BTreeMap::new();
        for joined in &joined_orgs {
            let org = Organization::find_or_fail(joined.id).await?;
            let prefix = format!("{}/", org.full_path);
            by_id.insert(org.id, org);

            let descendants = Organization::query()
                .filter(Organization::full_path.starts_with(&prefix))
                .get()
                .await?;
            for child in descendants {
                by_id.insert(child.id, child);
            }
        }
        by_id.into_values().collect()
    };

    // Map full_path -> direct role so we can compute inherited roles cleanly without extra queries.
    let direct_by_path: Vec<(String, OrganizationRole)> = joined_orgs
        .iter()
        .map(|org| (org.full_path.clone(), org.join.role))
        .collect();

    let mut organizations = Vec::with_capacity(all_orgs.len());
    for org in all_orgs {
        let members_count = org.members().query().count().await?;
        let children_count = Organization::query()
            .filter(Organization::parent_id.eq(org.id))
            .count()
            .await?;

        let direct = direct_roles.get(&org.id).copied();
        let mut best_inherited: Option<OrganizationRole> = None;
        for (ancestor_path, ancestor_role) in &direct_by_path {
            if org.full_path.starts_with(&format!("{ancestor_path}/"))
                && best_inherited.is_none_or(|current| ancestor_role.rank() > current.rank())
            {
                best_inherited = Some(*ancestor_role);
            }
        }

        let (role, is_inherited) = match (direct, best_inherited) {
            (Some(d), Some(i)) if i.rank() > d.rank() => (Some(i), true),
            (Some(d), _) => (Some(d), false),
            (None, Some(i)) => (Some(i), true),
            (None, None) => (None, false),
        };

        let is_member = role.is_some();
        let can_manage = is_platform_admin || role.is_some_and(OrganizationRole::can_manage);

        organizations.push(WorkspaceOrganization {
            id: org.id,
            parent_id: org.parent_id,
            initials: org.initials(),
            name: org.name,
            slug: org.slug,
            full_path: org.full_path,
            description: org.description,
            role,
            role_label: role.map(OrganizationRole::label),
            is_member,
            is_inherited,
            can_manage,
            members_count,
            children_count,
            created_at: org.created_at.to_string(),
        });
    }

    // Order direct/inherited member orgs first (by full_path so parent precedes children), then support-access orgs.
    organizations.sort_by(|left, right| {
        (!left.is_member)
            .cmp(&(!right.is_member))
            .then_with(|| left.full_path.cmp(&right.full_path))
    });

    Ok(inertia::render("Dashboard", props! { organizations }))
}
