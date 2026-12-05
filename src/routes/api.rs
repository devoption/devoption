use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{cargo_packages, feedback, node_check_ins, node_deployments, node_observations};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.get("/cargo/{organization_id}/index/{*path}", cargo_packages::index);
    route.get(
        "/cargo/{organization_id}/download/{name}/{version}",
        cargo_packages::download,
    );

    route.post("/v1/projects/{project_id}/feedback", feedback::intake);

    route.post("/v1/infrastructure/nodes/{node_id}/enroll", node_check_ins::enroll);
    route.post("/v1/infrastructure/nodes/{node_id}/check-in", node_check_ins::store);

    route.post(
        "/v1/infrastructure/nodes/{node_id}/deployments/claim",
        node_deployments::claim,
    );
    route.get(
        "/v1/infrastructure/nodes/{node_id}/deployments/{deployment_id}/files/{role}",
        node_deployments::download,
    );
    route.post(
        "/v1/infrastructure/nodes/{node_id}/deployments/{deployment_id}/result",
        node_deployments::finish,
    );

    route.post(
        "/v1/infrastructure/nodes/{node_id}/deployments/observations",
        node_observations::store,
    );

    route.fallback(async || laravel::abort(404));
}
