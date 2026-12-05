use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::models::{CREDENTIAL_DAYS, ClusterNode};
use crate::support::infrastructure::{self, INVITATION_PREFIX, NODE_PREFIX};

pub async fn enroll(Params(node_id): Params<u64>, request: Request) -> laravel::Result<Response> {
    laravel::abort_unless(infrastructure::endpoint_is_secure(&request), 403)?;
    let Some(digest) = infrastructure::digest_from_request(&request, INVITATION_PREFIX) else {
        return Ok(unauthorized());
    };
    laravel::db::transaction(async |_| {
        let now = laravel::now();
        let Some(mut node) = ClusterNode::query()
            .filter(
                ClusterNode::id.eq(node_id)
                    & ClusterNode::invitation_hash.eq(&digest)
                    & ClusterNode::invitation_expires_at.gt(now.timestamp()),
            )
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(unauthorized());
        };
        let credential = infrastructure::token(NODE_PREFIX);
        let expires = now.plus(CREDENTIAL_DAYS.days()).timestamp();
        update!(node {
            invitation_hash: None::<String>,
            invitation_expires_at: None::<Timestamp>,
            credential_hash: Some(infrastructure::token_digest(&credential)),
            credential_expires_at: Some(expires),
            last_seen_at: Some(now.timestamp()),
            revoked_at: None::<Timestamp>,
        })
        .await?;
        infrastructure::record(node.cluster_id, Some(node.id), None, "node_enrolled", Some(&node.name)).await?;
        Ok(Json(json!({
            "node_id": node.id, "credential": credential, "expires_at": expires.to_string(),
        }))
        .into_response()
        .with_status(StatusCode::CREATED)
        .with_header("cache-control", "no-store"))
    })
    .await
}

pub async fn store(Params(node_id): Params<u64>, request: Request) -> laravel::Result<Response> {
    laravel::abort_unless(infrastructure::endpoint_is_secure(&request), 403)?;
    let Some(digest) = infrastructure::digest_from_request(&request, NODE_PREFIX) else {
        return Ok(unauthorized());
    };
    laravel::db::transaction(async |_| {
        let now = laravel::now().timestamp();
        let Some(mut node) = ClusterNode::query()
            .filter(
                ClusterNode::id.eq(node_id)
                    & ClusterNode::credential_hash.eq(&digest)
                    & ClusterNode::credential_expires_at.gt(now)
                    & ClusterNode::revoked_at.is_null(),
            )
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(unauthorized());
        };
        if node
            .last_seen_at
            .is_none_or(|previous| now.as_second() - previous.as_second() >= 30)
        {
            update!(node {
                last_seen_at: Some(now)
            })
            .await?;
        }
        Ok(StatusCode::NO_CONTENT
            .into_response()
            .with_header("cache-control", "no-store"))
    })
    .await
}

fn unauthorized() -> Response {
    Json(json!({ "message": "Valid credentials for this node are required." }))
        .into_response()
        .with_status(StatusCode::UNAUTHORIZED)
        .with_header("www-authenticate", "Bearer")
        .with_header("cache-control", "no-store")
}
