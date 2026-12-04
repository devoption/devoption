use laravel::inertia;
use laravel::model::joined;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::dashboard;
use crate::models::{Organization, OrganizationMembership, OrganizationPolicy, OrganizationRole, User};

#[laravel::input]
#[validate(authenticated)]
pub struct AddOrganizationMember {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[serde(default)]
    role: OrganizationRole,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateOrganizationMember {
    role: OrganizationRole,
}

pub async fn store(actor: User, organization: Organization, form: AddOrganizationMember) -> laravel::Result<Redirect> {
    actor
        .authorize(OrganizationPolicy::manage_members, &organization)
        .await?;

    let is_platform_admin = actor.is_admin().await?;
    let actor_role = organization.role_for(&actor).await?;
    let can_assign_owner = is_platform_admin || actor_role.is_some_and(OrganizationRole::is_owner);

    if form.role.is_owner() && !can_assign_owner {
        invalid!(role => "Only organization owners can assign the Owner role.");
    }

    let Some(target) = User::first_where(User::email.eq(form.email.as_str())).await? else {
        invalid!(email => "No user account was found with that email address.");
    };

    if !target.has_access().await? {
        invalid!(email => "That user must be approved by an administrator before joining an organization.");
    }

    if organization.direct_role_for(&target).await?.is_some() {
        invalid!(email => "That user is already a direct member of this organization.");
    }

    organization
        .members()
        .attach((&target, joined!(OrganizationMembership { role: form.role })))
        .await?;

    inertia::flash("toast", format!("Added {} as {}.", target.name(), form.role.label()))?;

    Ok(Redirect::back())
}

pub async fn update(
    actor: User,
    organization: Organization,
    target: User,
    form: UpdateOrganizationMember,
) -> laravel::Result<Redirect> {
    actor
        .authorize(OrganizationPolicy::manage_members, &organization)
        .await?;

    let current_role = organization.direct_role_for(&target).await?.or_abort(404)?;

    let is_platform_admin = actor.is_admin().await?;
    let actor_role = organization.role_for(&actor).await?;
    let can_manage_owners = is_platform_admin || actor_role.is_some_and(OrganizationRole::is_owner);

    if (current_role.is_owner() || form.role.is_owner()) && !can_manage_owners {
        invalid!(role => "Only organization owners can grant or modify the Owner role.");
    }

    // Root organizations must keep at least one direct owner; sub-orgs inherit ownership from parent orgs.
    if organization.parent_id.is_none()
        && current_role.is_owner()
        && !form.role.is_owner()
        && organization.owners_count().await? <= 1
    {
        invalid!(role => "Every top-level organization must keep at least one owner.");
    }

    organization
        .members()
        .update_join_row(&target, joined!(OrganizationMembership { role: form.role }))
        .await?;

    inertia::flash("toast", format!("Updated {} to {}.", target.name(), form.role.label()))?;

    Ok(Redirect::back())
}

pub async fn destroy(actor: User, organization: Organization, target: User) -> laravel::Result<Redirect> {
    let leaving_self = actor.id == target.id;
    if !leaving_self {
        actor
            .authorize(OrganizationPolicy::manage_members, &organization)
            .await?;
    }

    let current_role = organization.direct_role_for(&target).await?.or_abort(404)?;

    if !leaving_self && current_role.is_owner() {
        let is_platform_admin = actor.is_admin().await?;
        let actor_role = organization.role_for(&actor).await?;
        if !is_platform_admin && !actor_role.is_some_and(OrganizationRole::is_owner) {
            laravel::abort!(403);
        }
    }

    if organization.parent_id.is_none() && current_role.is_owner() && organization.owners_count().await? <= 1 {
        invalid!(member => "Assign another owner before removing the last owner.");
    }

    let name = target.name();
    organization.members().detach(&target).await?;

    if leaving_self {
        inertia::flash("toast", format!("Left organization {}.", organization.name))?;
        return Ok(redirect!(dashboard::show));
    }

    inertia::flash("toast", format!("Removed {name} from {}.", organization.name))?;

    Ok(Redirect::back())
}
