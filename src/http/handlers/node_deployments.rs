use laravel::http::File;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{ClusterNode, DeploymentWorker, PipelineArtifact, ReleaseDeployment};
use crate::support::{infrastructure, pipelines, release_deployments as deploy};

#[laravel::input]
#[validate(anyone)]
pub struct DeploymentResult {
    #[validate(required, max_length(24))]
    outcome: String,
}

pub async fn claim(Params(node_id): Params<u64>, request: Request) -> laravel::Result<Response> {
    laravel::db::transaction(async |_| {
        let node = authenticate(node_id, &request, true).await?;
        let now = laravel::now().timestamp();
        if let Some(mut worker) = DeploymentWorker::first_where(DeploymentWorker::node_id.eq(node_id)).await? {
            if now.as_second() - worker.last_poll_at.as_second() >= 30 {
                update!(worker { last_poll_at: now }).await?;
            }
        } else {
            create!(DeploymentWorker {
                node_id,
                last_poll_at: now
            })
            .await?;
        }
        let row = if let Some(row) = ReleaseDeployment::first_where(
            ReleaseDeployment::node_id.eq(node_id) & ReleaseDeployment::status.eq("running"),
        )
        .await?
        {
            Some(row)
        } else {
            ReleaseDeployment::query()
                .filter(ReleaseDeployment::node_id.eq(node_id) & ReleaseDeployment::status.eq("queued"))
                .order_by(ReleaseDeployment::id.asc())
                .first()
                .await?
        };
        let Some(mut row) = row else {
            return Ok(no_content());
        };
        if !eligible(&row, &node).await? {
            update!(row {
                status: "failed",
                diagnostic: Some("placement_changed")
            })
            .await?;
            infrastructure::record(
                row.cluster_id,
                Some(node_id),
                None,
                "deployment_failed",
                Some(&format!("Deployment #{}: placement changed", row.id)),
            )
            .await?;
            return Ok(no_content());
        }
        if row.status == "queued" {
            update!(row {
                status: "running",
                diagnostic: Some("starting")
            })
            .await?;
            infrastructure::record(
                row.cluster_id,
                Some(node_id),
                None,
                "deployment_started",
                Some(&format!("Deployment #{}", row.id)),
            )
            .await?;
        }
        Ok(Json(json!({
            "id": row.id, "repository_id": row.repository_id, "run_id": row.run_id, "digest": row.digest,
        }))
        .into_response()
        .with_header("cache-control", "no-store"))
    })
    .await
}

pub async fn download(
    Params((node_id, deployment_id, role)): Params<(u64, u64, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let node = authenticate(node_id, &request, false).await?;
    if role != "package" && !deploy::EVIDENCE_ROLES.contains(&role.as_str()) {
        laravel::abort!(404);
    }
    let row = assigned(node_id, deployment_id).await?;
    if row.status != "running" || !eligible(&row, &node).await? {
        laravel::abort!(404);
    }
    let mut item = PipelineArtifact::query().filter(PipelineArtifact::run_id.eq(row.run_id));
    if role == "package" {
        let architecture_role = match node.architecture {
            crate::models::NodeArchitecture::Aarch64 => "package-linux-arm64",
            crate::models::NodeArchitecture::X86_64 => "package-linux-amd64",
        };
        item = item.filter(
            PipelineArtifact::role.is_in([architecture_role, "package"]) & PipelineArtifact::digest.eq(&row.digest),
        );
    } else {
        item = item.filter(PipelineArtifact::role.eq(&role));
    }
    let item = item.first().await?.or_abort(404)?;
    let path = pipelines::registry::blob_path(&pipelines::root(), &item.digest)?;
    let meta = tokio::fs::symlink_metadata(&path).await.ok().or_abort(404)?;
    if !meta.is_file() || i64::try_from(meta.len()).ok() != Some(item.byte_count) {
        laravel::abort!(404);
    }
    Ok(File::download(path)
        .name(item.filename)
        .into_response()
        .with_header("cache-control", "private, no-store")
        .with_header("x-content-type-options", "nosniff"))
}

pub async fn finish(
    Params((node_id, deployment_id)): Params<(u64, u64)>,
    request: Request,
) -> laravel::Result<Response> {
    authenticate(node_id, &request, false).await?;
    let result: DeploymentResult = request.validate().await?;
    let outcome = result.outcome.as_str();
    let status = match outcome {
        "healthy" => "succeeded",
        "profile_missing" | "invalid_bundle" | "startup_failed" | "switch_failed" | "placement_changed" => "failed",
        _ => laravel::abort!(422),
    };
    laravel::db::transaction(async |_| {
        authenticate(node_id, &request, true).await?;
        let mut row = assigned(node_id, deployment_id).await?;
        if row.status == status && row.diagnostic.as_deref() == Some(outcome) {
            return Ok(no_content());
        }
        if row.status != "running" {
            laravel::abort!(409);
        }
        update!(row {
            status,
            diagnostic: Some(outcome)
        })
        .await?;
        let event = if status == "succeeded" {
            "deployment_succeeded"
        } else {
            "deployment_failed"
        };
        infrastructure::record(
            row.cluster_id,
            Some(node_id),
            None,
            event,
            Some(&format!("Deployment #{}: {outcome}", row.id)),
        )
        .await?;
        Ok(no_content())
    })
    .await
}

async fn assigned(node_id: u64, deployment_id: u64) -> laravel::Result<ReleaseDeployment> {
    ReleaseDeployment::first_where(ReleaseDeployment::id.eq(deployment_id) & ReleaseDeployment::node_id.eq(node_id))
        .await?
        .or_abort(404)
}

async fn eligible(row: &ReleaseDeployment, node: &ClusterNode) -> laravel::Result<bool> {
    Ok(row.cluster_id == node.cluster_id
        && deploy::granted(row.repository_id, row.cluster_id).await?
        && deploy::eligible_node(row.cluster_id)
            .await?
            .is_some_and(|eligible| eligible.id == node.id))
}

pub(super) async fn authenticate(node_id: u64, request: &Request, lock: bool) -> laravel::Result<ClusterNode> {
    laravel::abort_unless(infrastructure::endpoint_is_secure(request), 403)?;
    let digest = infrastructure::digest_from_request(request, infrastructure::NODE_PREFIX).or_abort(401)?;
    let mut query = ClusterNode::query().filter(
        ClusterNode::id.eq(node_id)
            & ClusterNode::credential_hash.eq(digest)
            & ClusterNode::credential_expires_at.gt(laravel::now().timestamp())
            & ClusterNode::revoked_at.is_null(),
    );
    if lock {
        query = query.lock_for_update();
    }
    query.first().await?.or_abort(401)
}

fn no_content() -> Response {
    StatusCode::NO_CONTENT
        .into_response()
        .with_header("cache-control", "no-store")
}
