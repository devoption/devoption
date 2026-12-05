use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::{Value, json};
use std::collections::BTreeMap;

use crate::models::{
    Cluster, ClusterGrant, ClusterNode, ClusterScope, INVITATION_MINUTES, InfrastructureEvent, NodeArchitecture,
    Organization, Project, User,
};
use crate::support::infrastructure::{self, INVITATION_PREFIX, grant_label, record, token_digest};

#[laravel::input]
#[validate(authenticated)]
struct ClusterInput {
    #[validate(required, max_length(80), unique(Cluster::name))]
    name: String,
    scope: ClusterScope,
    organization_id: Option<u64>,
    project_id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
struct GrantInput {
    organization_id: Option<u64>,
    project_id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
struct NodeInput {
    #[validate(required, max_length(63))]
    name: String,
    architecture: NodeArchitecture,
}

async fn authorize(actor: &User) -> laravel::Result<()> {
    laravel::abort_unless(actor.is_admin().await?, 403)
}

fn cluster_url(id: u64) -> String {
    format!("/admin/infrastructure/clusters/{id}")
}

async fn locked_cluster(id: u64) -> laravel::Result<Cluster> {
    Cluster::query()
        .filter(Cluster::id.eq(id))
        .lock_for_update()
        .first()
        .await?
        .or_abort(404)
}

async fn locked_node(cluster_id: u64, id: u64) -> laravel::Result<ClusterNode> {
    ClusterNode::query()
        .filter(ClusterNode::id.eq(id) & ClusterNode::cluster_id.eq(cluster_id))
        .lock_for_update()
        .first()
        .await?
        .or_abort(404)
}

async fn recipients() -> laravel::Result<Value> {
    let organizations = Organization::query().order_by(Organization::full_path).get().await?;
    let paths: BTreeMap<_, _> = organizations
        .iter()
        .map(|org| (org.id, org.full_path.as_str()))
        .collect();
    let projects = Project::query().order_by(Project::slug).get().await?;
    Ok(json!({
        "organizations": organizations.iter().map(|org| json!({ "id": org.id, "label": org.full_path }))
            .collect::<Vec<_>>(),
        "projects": projects.iter().filter_map(|project| paths.get(&project.organization_id).map(|org|
            json!({ "id": project.id, "label": format!("{org}/{}", project.slug) }))).collect::<Vec<_>>(),
    }))
}

pub async fn index(Authenticated(actor): Authenticated<User>) -> laravel::Result<Page> {
    authorize(&actor).await?;
    let clusters = Cluster::query().order_by(Cluster::name).get().await?;
    let nodes = ClusterNode::query().get().await?;
    let now = laravel::now().timestamp();
    let mut counts = BTreeMap::<u64, (usize, usize)>::new();
    for node in &nodes {
        let (total, connected) = counts.entry(node.cluster_id).or_default();
        *total += 1;
        *connected += usize::from(node.status(now) == "connected");
    }
    let mut rows = Vec::with_capacity(clusters.len());
    for cluster in clusters {
        let (node_count, connected_count) = counts.get(&cluster.id).copied().unwrap_or_default();
        rows.push(json!({
            "id": cluster.id, "name": cluster.name, "scope": cluster.scope,
            "owner": grant_label(cluster.organization_id, cluster.project_id).await?,
            "nodeCount": node_count, "connectedCount": connected_count,
        }));
    }
    Ok(inertia::render(
        "admin/Infrastructure",
        props! { clusters => rows, recipients => recipients().await? },
    ))
}

pub async fn store(Authenticated(actor): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    authorize(&actor).await?;
    let form: ClusterInput = request.validate().await?;
    match (form.scope, form.organization_id, form.project_id) {
        (ClusterScope::Shared, None, None) => {}
        (ClusterScope::Organization, Some(org), None) => {
            Organization::find(org).await?.or_abort(404)?;
        }
        (ClusterScope::Project, None, Some(project)) => {
            Project::find(project).await?.or_abort(404)?;
        }
        _ => {
            invalid!(scope => "Choose the owner that matches the cluster scope.");
        }
    }
    let id = laravel::db::transaction(async |_| {
        let cluster = create!(Cluster {
            name: form.name,
            scope: form.scope,
            organization_id: form.organization_id,
            project_id: form.project_id,
        })
        .await?;
        record(cluster.id, None, Some(actor.id), "cluster_created", None).await?;
        Ok(cluster.id)
    })
    .await?;
    Ok(Redirect::to(cluster_url(id)))
}

pub async fn show(
    Authenticated(actor): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<Page> {
    authorize(&actor).await?;
    let cluster = Cluster::find(id).await?.or_abort(404)?;
    let nodes = ClusterNode::query()
        .filter(ClusterNode::cluster_id.eq(id))
        .order_by(ClusterNode::name)
        .get()
        .await?;
    let now = laravel::now().timestamp();
    let node_ids: Vec<_> = nodes.iter().map(|node| node.id).collect();
    let measurements = crate::models::NodeObservation::query()
        .filter(crate::models::NodeObservation::node_id.is_in(node_ids))
        .get()
        .await?;
    let nodes: Vec<_> = nodes
        .into_iter()
        .map(|node| {
            let status = node.status(now);
            json!({
                "id": node.id, "name": node.name, "architecture": node.architecture,
                "status": status, "lastSeenAt": node.last_seen_at.map(|time| time.to_string()),
                "credentialExpiresAt": node.credential_expires_at.map(|time| time.to_string()),
                "resources": measurements.iter().find(|row| row.node_id == node.id).map(|row| json!({
                    "cpuCount": row.cpu_count, "load": f64::from(row.load_millis) / 1000.0,
                    "memoryUsed": row.memory_used, "memoryTotal": row.memory_total,
                    "diskUsed": row.disk_used, "diskTotal": row.disk_total, "sampledAt": row.sampled_at.to_string(),
                    "fresh": status == "connected" && now.as_second() - row.sampled_at.as_second() < crate::http::handlers::node_observations::FRESH_SECONDS,
                })),
            })
        })
        .collect();
    let grants = ClusterGrant::query()
        .filter(ClusterGrant::cluster_id.eq(id))
        .order_by(ClusterGrant::id)
        .get()
        .await?;
    let mut grant_rows = Vec::with_capacity(grants.len());
    for grant in grants {
        grant_rows.push(json!({
            "id": grant.id,
            "scope": if grant.project_id.is_some() { "Project" } else { "Organization" },
            "name": grant_label(grant.organization_id, grant.project_id).await?,
        }));
    }
    let events = InfrastructureEvent::query()
        .filter(InfrastructureEvent::cluster_id.eq(id))
        .order_by(InfrastructureEvent::id.desc())
        .limit(25)
        .get()
        .await?;
    let events: Vec<_> = events
        .into_iter()
        .map(|event| {
            json!({
                "id": event.id, "event": event.event, "detail": event.detail,
                "actorId": event.actor_id, "occurredAt": event.created_at.to_string(),
            })
        })
        .collect();
    Ok(inertia::render(
        "admin/Cluster",
        props! {
            cluster => json!({
                "id": cluster.id, "name": cluster.name, "scope": cluster.scope,
                "owner": grant_label(cluster.organization_id, cluster.project_id).await?,
            }),
            nodes, grants => grant_rows, events,
            recipients => if cluster.scope == ClusterScope::Shared { Some(recipients().await?) } else { None },
            canIssueInvitation => infrastructure::can_issue_invitation(&request),
        },
    )
    .with_header("cache-control", "no-store"))
}

pub async fn grant(
    Authenticated(actor): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<Redirect> {
    authorize(&actor).await?;
    let form: GrantInput = request.validate().await?;
    if form.organization_id.is_some() == form.project_id.is_some() {
        invalid!(project_id => "Choose one organization or project.");
    }
    laravel::db::transaction(async |_| {
        let cluster = locked_cluster(id).await?;
        laravel::abort_unless(cluster.scope == ClusterScope::Shared, 403)?;
        let label = grant_label(form.organization_id, form.project_id).await?;
        let recipient = match (form.organization_id, form.project_id) {
            (Some(org), None) => ClusterGrant::organization_id.eq(org),
            (None, Some(project)) => ClusterGrant::project_id.eq(project),
            _ => unreachable!(),
        };
        if !ClusterGrant::query()
            .filter(ClusterGrant::cluster_id.eq(id) & recipient)
            .exists()
            .await?
        {
            create!(ClusterGrant {
                cluster_id: id,
                organization_id: form.organization_id,
                project_id: form.project_id
            })
            .await?;
            record(id, None, Some(actor.id), "access_granted", Some(&label)).await?;
        }
        Ok(())
    })
    .await?;
    Ok(Redirect::to(cluster_url(id)))
}

pub async fn revoke_grant(
    Authenticated(actor): Authenticated<User>,
    Params((id, grant_id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    authorize(&actor).await?;
    laravel::db::transaction(async |_| {
        locked_cluster(id).await?;
        let grant = ClusterGrant::first_where(ClusterGrant::id.eq(grant_id) & ClusterGrant::cluster_id.eq(id))
            .await?
            .or_abort(404)?;
        let label = grant_label(grant.organization_id, grant.project_id).await?;
        grant.delete().await?;
        record(id, None, Some(actor.id), "access_revoked", Some(&label)).await
    })
    .await?;
    Ok(Redirect::to(cluster_url(id)))
}

pub async fn add_node(
    Authenticated(actor): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<Redirect> {
    authorize(&actor).await?;
    let form: NodeInput = request.validate().await?;
    let name = form.name.to_ascii_lowercase();
    if name.starts_with('-') || name.ends_with('-') || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        invalid!(name => "Use a hostname label with letters, numbers, and hyphens.");
    }
    laravel::db::transaction(async |_| {
        locked_cluster(id).await?;
        if ClusterNode::query()
            .filter(ClusterNode::cluster_id.eq(id) & ClusterNode::name.eq(&name))
            .exists()
            .await?
        {
            invalid!(name => "A node with that name already exists in this cluster.");
        }
        let node = create!(ClusterNode {
            cluster_id: id,
            name: &name,
            architecture: form.architecture
        })
        .await?;
        record(id, Some(node.id), Some(actor.id), "node_registered", Some(&name)).await
    })
    .await?;
    Ok(Redirect::to(cluster_url(id)))
}

pub async fn invite(
    Authenticated(actor): Authenticated<User>,
    Params((id, node_id)): Params<(u64, u64)>,
    request: Request,
) -> laravel::Result<Redirect> {
    authorize(&actor).await?;
    if !infrastructure::can_issue_invitation(&request) {
        laravel::abort!(403);
    }
    let secret = infrastructure::token(INVITATION_PREFIX);
    let expires = laravel::now().plus(INVITATION_MINUTES.minutes()).timestamp();
    laravel::db::transaction(async |_| {
        let mut node = locked_node(id, node_id).await?;
        update!(node {
            invitation_hash: Some(token_digest(&secret)),
            invitation_expires_at: Some(expires)
        })
        .await?;
        record(id, Some(node_id), Some(actor.id), "invitation_issued", Some(&node.name)).await
    })
    .await?;
    inertia::flash(
        "nodeInvitation",
        json!({
            "nodeId": node_id, "token": secret, "expiresAt": expires.to_string(),
            "url": format!("{}/{node_id}/enroll", infrastructure::control_url()),
        }),
    )?;
    Ok(Redirect::to(cluster_url(id)))
}

pub async fn revoke_node(
    Authenticated(actor): Authenticated<User>,
    Params((id, node_id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    authorize(&actor).await?;
    laravel::db::transaction(async |_| {
        let mut node = locked_node(id, node_id).await?;
        update!(node {
            invitation_hash: None::<String>,
            invitation_expires_at: None::<Timestamp>,
            credential_hash: None::<String>,
            credential_expires_at: None::<Timestamp>,
            revoked_at: Some(laravel::now().timestamp()),
        })
        .await?;
        record(id, Some(node_id), Some(actor.id), "node_revoked", Some(&node.name)).await
    })
    .await?;
    Ok(Redirect::to(cluster_url(id)))
}
