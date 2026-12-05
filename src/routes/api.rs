use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{cargo_packages, feedback};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.get("/cargo/{organization_id}/index/{*path}", cargo_packages::index);
    route.get(
        "/cargo/{organization_id}/download/{name}/{version}",
        cargo_packages::download,
    );

    route.post("/v1/projects/{project_id}/feedback", feedback::intake);

    route.fallback(async || laravel::abort(404));
}
