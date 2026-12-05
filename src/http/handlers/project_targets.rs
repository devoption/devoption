use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{ClusterNode, Organization, Project, ProjectPolicy, User};
use crate::support::infrastructure;

pub async fn index(actor: User, organization: Organization, project: Project) -> laravel::Result<Page> {
    actor.authorize(ProjectPolicy::update, &project).await?;
    let clusters = infrastructure::targets_for(&project).await?;
    let ids: Vec<_> = clusters.iter().map(|cluster| cluster.id).collect();
    let nodes = ClusterNode::query()
        .filter(ClusterNode::cluster_id.is_in(ids))
        .get()
        .await?;
    let now = laravel::now().timestamp();
    let targets: Vec<_> = clusters.into_iter().map(|cluster| {
        let count = nodes.iter().filter(|node| node.cluster_id == cluster.id && node.revoked_at.is_none()).count();
        let connected = nodes.iter().filter(|node| node.cluster_id == cluster.id && node.status(now) == "connected").count();
        json!({ "id": cluster.id, "name": cluster.name, "scope": cluster.scope, "nodeCount": count, "connectedCount": connected })
    }).collect();
    Ok(inertia::render(
        "projects/DeploymentTargets",
        props! {
            projectName => &project.name,
            projectUrl => project.url(&organization),
            targets,
        },
    ))
}
