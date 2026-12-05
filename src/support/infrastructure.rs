use laravel::model::create;
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use crate::models::{Cluster, ClusterGrant, ClusterScope, InfrastructureEvent, Organization, Project};

pub const INVITATION_PREFIX: &str = "dvi_";
pub const NODE_PREFIX: &str = "dvn_";

pub fn token(prefix: &str) -> String {
    format!("{prefix}{}", laravel::str::random(48))
}

pub fn token_digest(raw: &str) -> String {
    hex::encode(Sha256::digest(raw.as_bytes()))
}

pub fn digest_from_request(request: &Request, prefix: &str) -> Option<String> {
    let token = request.bearer_token()?;
    let body = token.strip_prefix(prefix)?;
    if body.len() != 48 || !body.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    Some(token_digest(token))
}

fn is_loopback_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

fn allows_local_http() -> bool {
    matches!(laravel::config().app.env.as_str(), "local" | "testing")
}

pub fn endpoint_is_secure(request: &Request) -> bool {
    request.is_secure() || (allows_local_http() && request.ip().is_loopback() && is_loopback_host(&request.host()))
}

pub fn can_issue_invitation(request: &Request) -> bool {
    endpoint_is_secure(request)
        && url::Url::parse(&laravel::config().app.url).is_ok_and(|url| {
            url.username().is_empty()
                && url.password().is_none()
                && url.path() == "/"
                && url.query().is_none()
                && url.fragment().is_none()
                && (url.scheme() == "https"
                    || (allows_local_http() && url.scheme() == "http" && url.host_str().is_some_and(is_loopback_host)))
        })
}

pub fn control_url() -> String {
    format!(
        "{}/api/v1/infrastructure/nodes",
        laravel::config().app.url.trim_end_matches('/')
    )
}

pub async fn record(
    cluster_id: u64,
    node_id: Option<u64>,
    actor_id: Option<u64>,
    event: &str,
    detail: Option<&str>,
) -> laravel::Result<()> {
    create!(InfrastructureEvent {
        cluster_id,
        node_id,
        actor_id,
        event,
        detail
    })
    .await?;
    Ok(())
}

pub async fn grant_label(organization_id: Option<u64>, project_id: Option<u64>) -> laravel::Result<String> {
    match (organization_id, project_id) {
        (Some(org), None) => Ok(Organization::find_or_fail(org).await?.full_path),
        (None, Some(project)) => {
            let project = Project::find_or_fail(project).await?;
            let organization = Organization::find_or_fail(project.organization_id).await?;
            Ok(format!("{}/{}", organization.full_path, project.slug))
        }
        _ => Ok("Platform".into()),
    }
}

pub async fn targets_for(project: &Project) -> laravel::Result<Vec<Cluster>> {
    let grants = ClusterGrant::query()
        .filter(ClusterGrant::organization_id.eq(project.organization_id) | ClusterGrant::project_id.eq(project.id))
        .get()
        .await?;
    let ids: Vec<u64> = grants.into_iter().map(|grant| grant.cluster_id).collect();
    Cluster::query()
        .filter(
            (Cluster::scope.eq(ClusterScope::Shared) & Cluster::id.is_in(ids))
                | (Cluster::scope.eq(ClusterScope::Organization)
                    & Cluster::organization_id.eq(project.organization_id))
                | (Cluster::scope.eq(ClusterScope::Project) & Cluster::project_id.eq(project.id)),
        )
        .order_by(Cluster::name)
        .get()
        .await
}
