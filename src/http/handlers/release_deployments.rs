use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::models::{
    Cluster, ClusterNode, DeploymentObservation, PENDING_DEPLOYMENT_STATES, Project, ReleaseDeployment, Repository,
    RepositoryPolicy, RepositoryRelease, User,
};
use crate::support::{infrastructure, release_deployments as deploy};

#[laravel::input]
#[validate(authenticated)]
struct DeployRelease {
    #[validate(min_value(1))]
    cluster_id: u64,
}

pub async fn store(actor: User, repository: Repository, id: u64, request: Request) -> laravel::Result<Redirect> {
    actor.authorize(RepositoryPolicy::update, &repository).await?;
    let form: DeployRelease = request.validate().await?;
    let release = RepositoryRelease::first_where(
        RepositoryRelease::repository_id.eq(repository.id) & RepositoryRelease::id.eq(id),
    )
    .await?
    .or_abort(404)?;
    if !deploy::granted(repository.id, form.cluster_id).await? {
        laravel::abort!(404);
    }
    let Some(bundle) = deploy::bundle(&repository, &release).await? else {
        invalid!(cluster_id => "This release has no signed Linux application bundle.");
    };
    let queued = laravel::db::transaction(async |_| {
        Cluster::query()
            .filter(Cluster::id.eq(form.cluster_id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        if !deploy::granted(repository.id, form.cluster_id).await? {
            laravel::abort!(404);
        }
        let Some(node) = deploy::eligible_node(form.cluster_id).await? else {
            return Ok(false);
        };
        let Some(package) = bundle.package_for(node.architecture) else {
            invalid!(cluster_id => "This release does not contain a bundle for the node architecture.");
        };
        let node = ClusterNode::query()
            .filter(ClusterNode::id.eq(node.id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        if node.status(laravel::now().timestamp()) != "connected" {
            return Ok(false);
        }
        if !deploy::worker_ready(node.id).await? {
            invalid!(cluster_id => "The node has not checked in with a deployment worker.");
        }
        if ReleaseDeployment::query()
            .filter(
                ReleaseDeployment::repository_id.eq(repository.id)
                    & ReleaseDeployment::cluster_id.eq(form.cluster_id)
                    & ReleaseDeployment::status.is_in(PENDING_DEPLOYMENT_STATES),
            )
            .exists()
            .await?
        {
            invalid!(cluster_id => "A deployment is already in progress for this application on this cluster.");
        }
        let row = create!(ReleaseDeployment {
            repository_id: repository.id,
            release_id: release.id,
            run_id: bundle.run_id,
            cluster_id: form.cluster_id,
            node_id: node.id,
            requested_by: Some(actor.id),
            digest: &package.digest,
            status: "queued",
            diagnostic: None::<String>,
        })
        .await?;
        infrastructure::record(
            form.cluster_id,
            Some(node.id),
            Some(actor.id),
            "deployment_queued",
            Some(&format!("Deployment #{}", row.id)),
        )
        .await?;
        Ok(true)
    })
    .await?;
    if !queued {
        invalid!(cluster_id => "Deployment requires exactly one connected and non-revoked node.");
    }
    inertia::flash("toast", format!("Queued {} for deployment.", release.tag_name))?;
    Ok(Redirect::to(format!("{}/-/releases/{id}", repository.url())))
}

pub async fn page(actor: &User, repository: &Repository, release: &RepositoryRelease) -> laravel::Result<Value> {
    let manager = actor.can(RepositoryPolicy::update, repository).await?;
    if !manager {
        return Ok(Value::Null);
    }
    let bundle = deploy::bundle(repository, release).await?;
    let signed = bundle.is_some();
    let project = Project::find_or_fail(repository.project_id).await?;
    let clusters = infrastructure::targets_for(&project).await?;
    let mut targets = Vec::new();
    if let Some(bundle) = bundle {
        for cluster in &clusters {
            let (available, reason) = match deploy::eligible_node(cluster.id).await? {
                None => (false, Some("requires one connected node")),
                Some(node) if bundle.package_for(node.architecture).is_none() => (false, Some("architecture mismatch")),
                Some(node) if !deploy::worker_ready(node.id).await? => (false, Some("deployment worker not ready")),
                _ => (true, None),
            };
            targets.push(json!({
                "id": cluster.id, "name": cluster.name,
                "available": available, "reason": reason,
            }));
        }
    }
    let history = ReleaseDeployment::query()
        .filter(ReleaseDeployment::repository_id.eq(repository.id) & ReleaseDeployment::release_id.eq(release.id))
        .order_by(ReleaseDeployment::id.desc())
        .limit(25)
        .get()
        .await?;
    let run_ids: Vec<_> = history.iter().map(|run| run.id).collect();
    let observations = DeploymentObservation::query()
        .filter(DeploymentObservation::deployment_id.is_in(run_ids))
        .get()
        .await?;
    let node_ids: Vec<_> = history.iter().map(|run| run.node_id).collect();
    let nodes = ClusterNode::query()
        .filter(ClusterNode::id.is_in(&node_ids))
        .get()
        .await?;
    let mut runs = Vec::with_capacity(history.len());
    let now = laravel::now().timestamp();
    for run in history {
        let cluster = clusters.iter().find(|cluster| cluster.id == run.cluster_id);
        let node = nodes.iter().find(|node| node.id == run.node_id);
        let observation = cluster.and_then(|_| observations.iter().find(|entry| entry.deployment_id == run.id));
        let current = run.status == "succeeded"
            && !ReleaseDeployment::query()
                .filter(
                    ReleaseDeployment::repository_id.eq(repository.id)
                        & ReleaseDeployment::node_id.eq(run.node_id)
                        & ReleaseDeployment::status.eq("succeeded")
                        & ReleaseDeployment::id.gt(run.id),
                )
                .exists()
                .await?;
        let fresh = current
            && node.is_some_and(|node| node.status(now) == "connected")
            && observation.is_some_and(|sample| {
                now.as_second() - sample.sampled_at.as_second() < super::node_observations::FRESH_SECONDS
            });
        let health = if !current {
            "historical"
        } else if fresh {
            if observation.is_some_and(|sample| sample.healthy) {
                "healthy"
            } else {
                "unhealthy"
            }
        } else if observation.is_some() {
            "stale"
        } else {
            "unobserved"
        };
        runs.push(json!({
            "id": run.id, "target": cluster.map_or("Former target", |cluster| &cluster.name),
            "node": cluster.and(node).map(|node| &node.name), "architecture": cluster.and(node).map(|node| node.architecture),
            "digest": run.digest, "status": run.status, "diagnostic": run.diagnostic, "pipelineId": run.run_id,
            "updatedAt": run.updated_at.to_string(), "health": health,
            "observedAt": observation.map(|sample| sample.sampled_at.to_string()),
            "endpoint": observation.filter(|sample| fresh && sample.healthy).and_then(|sample| sample.endpoint.as_deref()),
            "logs": observation.and_then(|sample| sample.logs.as_deref()),
        }));
    }
    Ok(json!({ "repositoryId": repository.id, "signed": signed, "targets": targets, "runs": runs }))
}
