use app::models::{
    Cluster, ClusterGrant, ClusterNode, InfrastructureEvent, Organization, Permission, Project, Role, User,
};
use app::support::infrastructure::token_digest;
use laravel::db::Json;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

const ADMIN: &str = "/admin/infrastructure";
const CLUSTERS: &str = "/admin/infrastructure/clusters";

#[laravel::test]
async fn shared_and_dedicated_placement_is_scoped_and_never_implicit(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().member().create().await?;
    let outsider = User::factory().member().create().await?;
    let role = create!(Role::factory() { permissions: Json(vec![Permission::AccessAdmin]) }).await?;
    outsider.roles().attach(&role).await?;

    app.get(ADMIN).await.assert_redirect_to("/login");
    app.get(ADMIN).acting_as(&outsider).await.assert_forbidden();
    app.post(CLUSTERS).acting_as(&outsider).await.assert_forbidden();
    app.get(ADMIN)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Infrastructure")
        .equals("clusters", json!([]));

    for (name, actor) in [("First Team", &owner), ("Second Team", &outsider)] {
        app.post("/organizations")
            .acting_as(&admin)
            .json(json!({ "name": name, "owner_id": actor.id }))
            .await
            .assert_redirect();
    }
    let org = Organization::find_by_full_path("first-team").await?.unwrap();
    for (space, actor, project) in [
        ("first-team", &owner, "one"),
        ("first-team", &owner, "two"),
        ("second-team", &outsider, "three"),
    ] {
        app.post(format!("/{space}/-/projects"))
            .acting_as(actor)
            .json(json!({ "name": project, "slug": project }))
            .await
            .assert_redirect();
    }
    let project = Project::find_in_organization(&org, "one").await?.unwrap();

    for (name, scope, org_id, project_id) in [
        ("Shared", "shared", None, None),
        ("Team-only", "organization", Some(org.id), None),
        ("One only", "project", None, Some(project.id)),
    ] {
        app.post(CLUSTERS)
            .acting_as(&admin)
            .json(json!({ "name": name, "scope": scope, "organization_id": org_id, "project_id": project_id }))
            .await
            .assert_redirect();
    }
    let invalid = app
        .post(CLUSTERS)
        .acting_as(&admin)
        .json(json!({ "name": "Invalid", "scope": "shared", "organization_id": org.id }))
        .await;
    invalid.assert_unprocessable().assert_invalid(&["scope"]);

    let shared = Cluster::first_where(Cluster::name.eq("Shared")).await?.unwrap();
    let dedicated = Cluster::first_where(Cluster::name.eq("One only")).await?.unwrap();
    let one = "/first-team/-/projects/one/deployment-targets";
    let two = "/first-team/-/projects/two/deployment-targets";
    let other = "/second-team/-/projects/three/deployment-targets";
    app.get(one)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("projects/DeploymentTargets")
        .has_count("targets", 2)
        .equals("targets.0.name", "One only")
        .equals("targets.1.name", "Team-only");
    app.get(two)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("targets", 1)
        .equals("targets.0.name", "Team-only");
    app.get(other)
        .acting_as(&outsider)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("targets", json!([]));
    app.get(one).acting_as(&outsider).await.assert_not_found();

    let grant_url = format!("{CLUSTERS}/{}/grants", shared.id);
    app.post(&grant_url)
        .acting_as(&owner)
        .json(json!({"project_id": project.id}))
        .await
        .assert_forbidden();
    app.post(format!("{CLUSTERS}/{}/grants", dedicated.id))
        .acting_as(&admin)
        .json(json!({ "organization_id": org.id }))
        .await
        .assert_forbidden();
    app.post(&grant_url)
        .acting_as(&admin)
        .json(json!({ "project_id": project.id }))
        .await
        .assert_redirect();
    app.get(one)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("targets", 3)
        .equals("targets.1.name", "Shared")
        .missing("targets.1.nodes");
    app.get(two)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("targets", 1);

    app.post(&grant_url)
        .acting_as(&admin)
        .json(json!({ "organization_id": org.id }))
        .await
        .assert_redirect();
    app.get(two)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("targets", 2);
    for grant in ClusterGrant::query().get().await? {
        app.delete(format!("{CLUSTERS}/{}/grants/{}", dedicated.id, grant.id))
            .acting_as(&admin)
            .await
            .assert_not_found();
        app.delete(format!("{grant_url}/{}", grant.id))
            .acting_as(&admin)
            .await
            .assert_redirect();
    }
    app.get(two)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("targets", 1);
    app.get(other)
        .acting_as(&outsider)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("targets", json!([]));
    assert_eq!(
        InfrastructureEvent::query()
            .filter(InfrastructureEvent::event.eq("access_revoked"))
            .count()
            .await?,
        2
    );
    Ok(())
}

#[laravel::test]
async fn node_invitations_and_credentials_are_bound_one_time_and_revocable(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let login = app
        .post("/login")
        .form([("email", admin.email.as_str()), ("password", "password")])
        .await;
    login.assert_authenticated_as(&admin);
    app.post(CLUSTERS)
        .acting_as(&admin)
        .json(json!({"name":"Nodes","scope":"shared"}))
        .await
        .assert_redirect();
    let cluster = Cluster::first_where(Cluster::name.eq("Nodes")).await?.unwrap();
    let cluster_url = format!("{CLUSTERS}/{}", cluster.id);
    for name in ["linux-one", "linux-two"] {
        app.post(format!("{cluster_url}/nodes"))
            .acting_as(&admin)
            .json(json!({"name":name,"architecture":"aarch64"}))
            .await
            .assert_redirect_to(&cluster_url);
    }
    let mut node = ClusterNode::first_where(ClusterNode::name.eq("linux-one"))
        .await?
        .unwrap();
    let other = ClusterNode::first_where(ClusterNode::name.eq("linux-two"))
        .await?
        .unwrap();
    let invite_url = format!("{cluster_url}/nodes/{}/invitation", node.id);
    let enroll = format!("/api/v1/infrastructure/nodes/{}/enroll", node.id);
    let heartbeat = format!("/api/v1/infrastructure/nodes/{}/check-in", node.id);
    let invite_result = app.post(&invite_url).with_cookies_from(&login).await;
    invite_result.assert_redirect_to(&cluster_url);
    let shown = app.get(&cluster_url).with_cookies_from(&invite_result).await;
    assert_eq!(shown.header("cache-control"), Some("no-store"));
    let page = shown.assert_ok().assert_inertia();
    page.component("admin/Cluster")
        .equals("nodes.0.status", "invited")
        .missing("nodes.0.invitationHash")
        .has_flash("nodeInvitation");
    let secret = page.page().flash["nodeInvitation"]["token"].as_str().unwrap();
    let stored = ClusterNode::find_or_fail(node.id).await?;
    assert_eq!(stored.invitation_hash.as_deref(), Some(token_digest(secret).as_str()));
    app.get(&cluster_url)
        .with_cookies_from(&shown)
        .await
        .assert_ok()
        .assert_inertia()
        .missing_flash("nodeInvitation");

    app.post(&enroll).await.assert_status(401);
    app.post(format!("/api/v1/infrastructure/nodes/{}/enroll", other.id))
        .header("Authorization", format!("Bearer {secret}"))
        .await
        .assert_status(401);
    app.post(&heartbeat)
        .header("Authorization", format!("Bearer {secret}"))
        .await
        .assert_status(401);
    let joined = app
        .post(&enroll)
        .header("Authorization", format!("Bearer {secret}"))
        .await;
    joined.assert_status(201);
    assert_eq!(joined.header("cache-control"), Some("no-store"));
    let payload = joined.json();
    let credential = payload["credential"].as_str().unwrap();
    app.post(&enroll)
        .header("Authorization", format!("Bearer {secret}"))
        .await
        .assert_status(401);
    app.post(format!("/api/v1/infrastructure/nodes/{}/check-in", other.id))
        .header("Authorization", format!("Bearer {credential}"))
        .await
        .assert_status(401);
    update!(node {
        last_seen_at: Some(laravel::now().minus(4.minutes()).timestamp())
    })
    .await?;
    app.get(&cluster_url)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("nodes.0.status", "offline");
    app.post(&heartbeat)
        .header("Authorization", format!("Bearer {credential}"))
        .json(json!({ "name": "untrusted", "cluster_id": 999, "ready": true }))
        .await
        .assert_status(204);
    app.get(&cluster_url)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("nodes.0.status", "connected")
        .equals("nodes.0.name", "linux-one")
        .missing("nodes.0.credentialHash");
    let stored = ClusterNode::find_or_fail(node.id).await?;
    assert_eq!(
        stored.credential_hash.as_deref(),
        Some(token_digest(credential).as_str())
    );

    update!(node {
        credential_expires_at: Some(laravel::now().minus(1.minutes()).timestamp())
    })
    .await?;
    app.post(&heartbeat)
        .header("Authorization", format!("Bearer {credential}"))
        .await
        .assert_status(401);
    let next = app.post(&invite_url).with_cookies_from(&shown).await;
    let next_page = app.get(&cluster_url).with_cookies_from(&next).await;
    let next_payload = next_page.assert_inertia();
    let next_secret = next_payload.page().flash["nodeInvitation"]["token"].as_str().unwrap();
    update!(node {
        invitation_expires_at: Some(laravel::now().minus(1.minutes()).timestamp())
    })
    .await?;
    app.post(&enroll)
        .header("Authorization", format!("Bearer {next_secret}"))
        .await
        .assert_status(401);
    let rotated = app.post(&invite_url).with_cookies_from(&next_page).await;
    let rotated_page = app.get(&cluster_url).with_cookies_from(&rotated).await.assert_inertia();
    let rotated_invitation = rotated_page.page().flash["nodeInvitation"]["token"].as_str().unwrap();
    let rotated_node = app
        .post(&enroll)
        .header("Authorization", format!("Bearer {rotated_invitation}"))
        .await;
    rotated_node.assert_status(201);
    let rotated_payload = rotated_node.json();
    let rotated_credential = rotated_payload["credential"].as_str().unwrap();
    app.post(&heartbeat)
        .header("Authorization", format!("Bearer {rotated_credential}"))
        .await
        .assert_status(204);
    app.delete(format!("{cluster_url}/nodes/{}/credential", node.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.post(&enroll)
        .header("Authorization", format!("Bearer {next_secret}"))
        .await
        .assert_status(401);
    app.post(&heartbeat)
        .header("Authorization", format!("Bearer {rotated_credential}"))
        .await
        .assert_status(401);
    let after = ClusterNode::find_or_fail(node.id).await?;
    assert!(after.credential_hash.is_none());
    assert!(after.invitation_hash.is_none());
    assert!(after.revoked_at.is_some());
    assert_eq!(
        InfrastructureEvent::query()
            .filter(InfrastructureEvent::event.eq("node_enrolled"))
            .count()
            .await?,
        2
    );
    Ok(())
}
