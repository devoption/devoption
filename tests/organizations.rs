use app::models::{Organization, OrganizationRole, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn only_admins_can_create_root_organizations_at_clean_namespace_urls(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let member = User::factory().member().create().await?;
    let outsider = User::factory().member().create().await?;
    let pending = User::factory().pending().create().await?;

    // Guests, pending users, and regular approved members cannot create root organizations.
    app.get("/organizations/new").await.assert_redirect_to("/login");
    app.get("/organizations/new")
        .acting_as(&pending)
        .await
        .assert_redirect_to("/pending-approval");
    app.get("/organizations/new")
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.post("/organizations")
        .acting_as(&member)
        .form([("name", "Forbidden Org")])
        .await
        .assert_forbidden();

    // Admin sees create page.
    app.get("/organizations/new")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("organizations/Create");

    // Reserved root slugs and `.git` suffixes are rejected.
    app.post("/organizations")
        .acting_as(&admin)
        .form([("name", "Admin"), ("slug", "admin")])
        .await
        .assert_redirect()
        .assert_invalid(&["slug"]);

    app.post("/organizations")
        .acting_as(&admin)
        .form([("name", "Git Repo"), ("slug", "my-org.git")])
        .await
        .assert_redirect()
        .assert_invalid(&["slug"]);

    // Admin creates an organization for `member` at clean root path `/devoption-labs` without joining it.
    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({
            "name": "DevOption Labs",
            "description": "Platform engineering team",
            "owner_id": member.id,
        }))
        .await
        .assert_redirect_to("/devoption-labs");

    let org = Organization::find_by_full_path("devoption-labs")
        .await?
        .expect("organization should be created");
    assert_eq!(org.role_for(&member).await?, Some(OrganizationRole::Owner));
    assert_eq!(org.role_for(&admin).await?, None);

    // Duplicate root slug is rejected.
    app.post("/organizations")
        .acting_as(&admin)
        .form([("name", "DevOption Labs")])
        .await
        .assert_redirect()
        .assert_invalid(&["slug"]);

    // Admin sees it on /dashboard with support access (`isMember: false`).
    app.get("/dashboard")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("organizations.0.fullPath", "devoption-labs")
        .equals("organizations.0.isMember", false)
        .equals("organizations.0.canManage", true);

    // Assigned owner sees it on /dashboard as Owner; outsider gets 404 on clean namespace URLs.
    app.get("/dashboard")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("organizations.0.fullPath", "devoption-labs")
        .equals("organizations.0.role", "owner")
        .equals("organizations.0.isMember", true);

    app.get("/devoption-labs")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("organizations/Show")
        .equals("organization.name", "DevOption Labs")
        .equals("organization.isSupportView", true)
        .equals("organization.canManage", true);

    app.get("/devoption-labs").acting_as(&outsider).await.assert_not_found();

    app.get("/devoption-labs/-/settings")
        .acting_as(&outsider)
        .await
        .assert_not_found();

    // Owner updates organization details & slug (including interior dots like `devoption.io`).
    app.patch("/devoption-labs/-/settings")
        .acting_as(&member)
        .form([
            ("name", "DevOption Core"),
            ("slug", "devoption.io"),
            ("description", "Core infrastructure"),
        ])
        .await
        .assert_redirect_to("/devoption.io/-/settings");

    let updated = Organization::find_or_fail(org.id).await?;
    assert_eq!(updated.name, "DevOption Core");
    assert_eq!(updated.slug, "devoption.io");
    assert_eq!(updated.full_path, "devoption.io");

    // Deleting requires exact full_path confirmation.
    app.delete("/devoption.io/-/settings")
        .acting_as(&member)
        .form([("confirmation", "wrong-path")])
        .await
        .assert_redirect()
        .assert_invalid(&["confirmation"]);

    app.assert_model_exists(&updated).await;

    app.delete("/devoption.io/-/settings")
        .acting_as(&member)
        .form([("confirmation", "devoption.io")])
        .await
        .assert_redirect_to("/dashboard");

    app.assert_model_missing(&updated).await;

    Ok(())
}

#[laravel::test]
async fn partners_can_create_nested_sub_organizations_with_inherited_access_and_path_cascading(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let partner_owner = User::factory().member().create().await?;
    let client_member = create!(User::factory().member() {
        first_name: "Elena",
        last_name: "Rostova",
        email: "elena@client.test",
    })
    .await?;
    let other_partner_owner = User::factory().member().create().await?;

    // Platform admin onboards two partner organizations.
    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({ "name": "Acme Agency", "owner_id": partner_owner.id }))
        .await
        .assert_redirect_to("/acme-agency");

    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({ "name": "Bravo Agency", "owner_id": other_partner_owner.id }))
        .await
        .assert_redirect_to("/bravo-agency");

    // Partner owner creates a client sub-org under `/acme-agency` (even though they cannot create root orgs).
    app.get("/acme-agency/-/new")
        .acting_as(&partner_owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("organizations/Create")
        .equals("parent.fullPath", "acme-agency");

    app.post("/acme-agency/-/organizations")
        .acting_as(&partner_owner)
        .json(json!({
            "name": "Portal Client",
            "slug": "portal",
            "description": "Acme's client workspace",
        }))
        .await
        .assert_redirect_to("/acme-agency/portal");

    // Another partner can use the exact same child slug `portal` under their own namespace!
    app.post("/bravo-agency/-/organizations")
        .acting_as(&other_partner_owner)
        .json(json!({ "name": "Bravo Portal", "slug": "portal" }))
        .await
        .assert_redirect_to("/bravo-agency/portal");

    // Partner owner automatically inherits Owner access on `/acme-agency/portal` and can add a client member.
    app.get("/acme-agency/portal")
        .acting_as(&partner_owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("organizations/Show")
        .equals("organization.fullPath", "acme-agency/portal")
        .equals("organization.isInheritedRole", true)
        .equals("organization.canManage", true);

    app.post("/acme-agency/portal/-/members")
        .acting_as(&partner_owner)
        .form([("email", client_member.email.as_str()), ("role", "member")])
        .await
        .assert_redirect();

    // Client member can view `/acme-agency/portal`, sees ONLY that sub-org on /dashboard, and gets 404 on `/acme-agency`!
    app.get("/acme-agency/portal")
        .acting_as(&client_member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("organizations/Show")
        .equals("organization.canManage", false);

    app.get("/acme-agency")
        .acting_as(&client_member)
        .await
        .assert_not_found();

    app.get("/acme-agency/portal/-/settings")
        .acting_as(&client_member)
        .await
        .assert_forbidden();

    app.get("/dashboard")
        .acting_as(&client_member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("organizations.0.fullPath", "acme-agency/portal");

    // Partner owner sees BOTH `/acme-agency` and inherited `/acme-agency/portal` on /dashboard.
    app.get("/dashboard")
        .acting_as(&partner_owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("organizations.0.fullPath", "acme-agency")
        .equals("organizations.1.fullPath", "acme-agency/portal")
        .equals("organizations.1.isInherited", true);

    // Renaming the parent org slug cascades `full_path` to all nested sub-organizations!
    app.patch("/acme-agency/-/settings")
        .acting_as(&partner_owner)
        .form([("name", "Acme Partners"), ("slug", "acme-partners")])
        .await
        .assert_redirect_to("/acme-partners/-/settings");

    assert!(Organization::find_by_full_path("acme-agency/portal").await?.is_none());
    let moved_child = Organization::find_by_full_path("acme-partners/portal")
        .await?
        .expect("descendant full_path should cascade on parent rename");
    assert_eq!(moved_child.slug, "portal");

    app.get("/acme-partners/portal")
        .acting_as(&client_member)
        .await
        .assert_ok();

    // Platform admin can view all organizations and sub-organizations in /admin/organizations.
    app.get("/admin/organizations")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Organizations");

    Ok(())
}

#[laravel::test]
async fn organization_owners_can_manage_members_and_roles(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().member().create().await?;
    let teammate = create!(User::factory().member() {
        first_name: "Grace",
        last_name: "Hopper",
        email: "grace@example.com",
    })
    .await?;
    let unapproved = create!(User::factory().pending() {
        email: "pending@example.com",
    })
    .await?;

    app.post("/organizations")
        .acting_as(&admin)
        .json(json!({ "name": "Acme Cloud", "owner_id": owner.id }))
        .await
        .assert_redirect_to("/acme-cloud");

    let org = Organization::find_by_full_path("acme-cloud")
        .await?
        .expect("organization should exist");

    // Cannot add an unapproved user.
    app.post("/acme-cloud/-/members")
        .acting_as(&owner)
        .form([("email", unapproved.email.as_str()), ("role", "member")])
        .await
        .assert_redirect()
        .assert_invalid(&["email"]);

    // Owner adds approved teammate as Member.
    app.post("/acme-cloud/-/members")
        .acting_as(&owner)
        .form([("email", "GRACE@example.com"), ("role", "member")])
        .await
        .assert_redirect();

    assert_eq!(org.role_for(&teammate).await?, Some(OrganizationRole::Member));

    // Owner cannot demote or remove themselves while they are the last owner of a top-level org.
    app.patch(format!("/acme-cloud/-/members/{}", owner.id))
        .acting_as(&owner)
        .json(json!({ "role": "admin" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["role"]);

    app.delete(format!("/acme-cloud/-/members/{}", owner.id))
        .acting_as(&owner)
        .await
        .assert_redirect()
        .assert_invalid(&["member"]);

    // Promote teammate to Admin — Admin can open settings, but cannot promote someone to Owner.
    app.patch(format!("/acme-cloud/-/members/{}", teammate.id))
        .acting_as(&owner)
        .json(json!({ "role": "admin" }))
        .await
        .assert_redirect();

    assert_eq!(org.role_for(&teammate).await?, Some(OrganizationRole::Admin));

    app.get("/acme-cloud/-/settings").acting_as(&teammate).await.assert_ok();

    app.patch(format!("/acme-cloud/-/members/{}", teammate.id))
        .acting_as(&teammate)
        .json(json!({ "role": "owner" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["role"]);

    // Teammate can leave the organization on their own.
    app.delete(format!("/acme-cloud/-/members/{}", teammate.id))
        .acting_as(&teammate)
        .await
        .assert_redirect_to("/dashboard");

    assert_eq!(org.role_for(&teammate).await?, None);

    Ok(())
}
