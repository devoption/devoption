use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::Validate;
use serde::Deserialize;
use url::{Host, Url};

use super::node_deployments;
use crate::models::{DeploymentObservation, NodeObservation, ReleaseDeployment};
use crate::support::release_deployments;

pub const FRESH_SECONDS: i64 = 90;
const MAX_LOG_BYTES: usize = 8 * 1024;

#[derive(Deserialize, Validate)]
struct Resources {
    cpu_count: i32,
    load_millis: i32,
    memory_used: i64,
    memory_total: i64,
    disk_used: i64,
    disk_total: i64,
}

#[derive(Deserialize, Validate)]
struct AppObservation {
    deployment_id: u64,
    endpoint: Option<String>,
    healthy: bool,
    logs: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
struct Observations {
    resources: Resources,
    apps: Vec<AppObservation>,
}

pub async fn store(Params(node_id): Params<u64>, request: Request) -> laravel::Result<Response> {
    node_deployments::authenticate(node_id, &request, false).await?;
    let input: Observations = request.validate().await?;
    if input.apps.len() > 12 || !input.resources.valid() || input.apps.iter().any(|app| !app.valid()) {
        laravel::abort!(422);
    }
    laravel::db::transaction(async |_| {
        let node = node_deployments::authenticate(node_id, &request, true).await?;
        let mut accepted = Vec::new();
        for app in input.apps {
            let Some(row) = ReleaseDeployment::first_where(
                ReleaseDeployment::id.eq(app.deployment_id) & ReleaseDeployment::node_id.eq(node_id),
            )
            .await?
            else {
                laravel::abort!(404);
            };
            if node.cluster_id != row.cluster_id
                || !release_deployments::granted(row.repository_id, row.cluster_id).await?
            {
                continue;
            }
            if row.status == "succeeded" {
                accepted.push(app);
            }
        }
        let now = laravel::now().timestamp();
        let Resources {
            cpu_count,
            load_millis,
            memory_used,
            memory_total,
            disk_used,
            disk_total,
        } = input.resources;
        if let Some(mut row) = NodeObservation::first_where(NodeObservation::node_id.eq(node_id)).await? {
            update!(row {
                cpu_count,
                load_millis,
                memory_used,
                memory_total,
                disk_used,
                disk_total,
                sampled_at: now
            })
            .await?;
        } else {
            create!(NodeObservation {
                node_id,
                cpu_count,
                load_millis,
                memory_used,
                memory_total,
                disk_used,
                disk_total,
                sampled_at: now
            })
            .await?;
        }
        for app in accepted {
            let AppObservation {
                deployment_id,
                endpoint,
                healthy,
                logs,
            } = app;
            if let Some(mut row) =
                DeploymentObservation::first_where(DeploymentObservation::deployment_id.eq(deployment_id)).await?
            {
                update!(row {
                    endpoint,
                    healthy,
                    logs,
                    sampled_at: now
                })
                .await?;
            } else {
                create!(DeploymentObservation {
                    deployment_id,
                    endpoint,
                    healthy,
                    logs,
                    sampled_at: now
                })
                .await?;
            }
        }
        Ok(StatusCode::NO_CONTENT
            .into_response()
            .with_header("cache-control", "no-store"))
    })
    .await
}

impl Resources {
    fn valid(&self) -> bool {
        (1..=65536).contains(&self.cpu_count)
            && (0..=100_000_000).contains(&self.load_millis)
            && self.memory_total > 0
            && (0..=self.memory_total).contains(&self.memory_used)
            && self.disk_total > 0
            && (0..=self.disk_total).contains(&self.disk_used)
    }
}

impl AppObservation {
    fn valid(&self) -> bool {
        self.deployment_id > 0
            && self.endpoint.as_deref().is_none_or(valid_endpoint)
            && self
                .logs
                .as_ref()
                .is_none_or(|logs| logs.len() <= MAX_LOG_BYTES && logs.lines().count() <= 40)
    }
}

fn valid_endpoint(value: &str) -> bool {
    if value.len() > 250 || value.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        return false;
    }
    let Ok(url) = Url::parse(value) else {
        return false;
    };
    let Some(host) = url.host() else {
        return false;
    };
    if !url.username().is_empty() || url.password().is_some() || url.query().is_some() || url.fragment().is_some() {
        return false;
    }
    url.scheme() == "https"
        || (url.scheme() == "http"
            && match host {
                Host::Domain(name) => name == "localhost",
                Host::Ipv4(address) => address.is_loopback(),
                Host::Ipv6(address) => address.is_loopback(),
            })
}
