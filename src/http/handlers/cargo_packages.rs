use laravel::http::File;
use laravel::prelude::*;

use crate::models::{
    CargoPackage, CargoVersion, Organization, OrganizationPolicy, PersonalAccessToken, PipelineArtifact, Repository,
    RepositoryPolicy, TokenScope, User,
};
use crate::support::{cargo_registry, pipelines};

pub async fn index(
    Params((organization_id, path)): Params<(u64, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let Some(actor) = authenticate(&request).await? else {
        return Ok(unauthorized());
    };
    let organization = Organization::find(organization_id).await?.or_abort(404)?;
    actor.authorize(OrganizationPolicy::view, &organization).await?;
    if path == "config.json" {
        let config = laravel::config();
        let origin = config.app.url.trim_end_matches('/');
        return Ok(Json(serde_json::json!({
            "dl": format!("{origin}/api/cargo/{organization_id}/download/{{crate}}/{{version}}"),
            "auth-required": true,
        }))
        .into_response()
        .with_header("cache-control", "private, no-store"));
    }
    let name = path.rsplit('/').next().unwrap_or_default();
    if !cargo_registry::valid_name(name) || cargo_registry::index_path(name) != path {
        laravel::abort!(404);
    }
    let package = visible_package(&actor, organization_id, name).await?;
    let versions = CargoVersion::query()
        .filter(
            CargoVersion::cargo_package_id.eq(package.id)
                & CargoVersion::release_id.is_not_null()
                & CargoVersion::artifact_id.is_not_null(),
        )
        .order_by(CargoVersion::id)
        .get()
        .await?;
    if versions.is_empty() {
        laravel::abort!(404);
    }
    let mut content = String::new();
    for version in versions {
        content.push_str(&serde_json::to_string(&version.index_entry.0)?);
        content.push('\n');
    }
    Ok(Response::new(content)
        .with_header("content-type", "text/plain; charset=utf-8")
        .with_header("cache-control", "private, no-store"))
}

pub async fn download(
    Params((organization_id, name, version)): Params<(u64, String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let Some(actor) = authenticate(&request).await? else {
        return Ok(unauthorized());
    };
    if !cargo_registry::valid_name(&name) || version.len() > 64 || semver::Version::parse(&version).is_err() {
        laravel::abort!(404);
    }
    let package = visible_package(&actor, organization_id, &name).await?;
    let selected = CargoVersion::first_where(
        CargoVersion::cargo_package_id.eq(package.id)
            & CargoVersion::version.eq(&version)
            & CargoVersion::release_id.is_not_null(),
    )
    .await?
    .or_abort(404)?;
    let artifact_id = selected.artifact_id.or_abort(404)?;
    let artifact = PipelineArtifact::find(artifact_id).await?.or_abort(404)?;
    let path = pipelines::registry::blob_path(&pipelines::root(), &artifact.digest)?;
    let meta = tokio::fs::symlink_metadata(&path).await.ok().or_abort(404)?;
    if !meta.is_file() || i64::try_from(meta.len()).ok() != Some(artifact.byte_count) {
        laravel::abort!(404);
    }
    Ok(File::download(path)
        .name(format!("{}-{version}.crate", package.name))
        .into_response()
        .with_header("cache-control", "private, no-store")
        .with_header("x-content-type-options", "nosniff"))
}

async fn visible_package(actor: &User, organization_id: u64, name: &str) -> laravel::Result<CargoPackage> {
    let package = CargoPackage::first_where(
        CargoPackage::organization_id.eq(organization_id) & CargoPackage::name_key.eq(cargo_registry::name_key(name)),
    )
    .await?
    .or_abort(404)?;
    let repository = Repository::find(package.repository_id.or_abort(404)?)
        .await?
        .or_abort(404)?;
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    Ok(package)
}

async fn authenticate(request: &Request) -> laravel::Result<Option<User>> {
    // Cargo sends the credential provider's token verbatim in Authorization.
    let Some(value) = request.header("authorization") else {
        return Ok(None);
    };
    if value.len() > 128 {
        return Ok(None);
    }
    let Some((actor, token)) = PersonalAccessToken::authenticate(value).await? else {
        return Ok(None);
    };
    if !token.scopes.contains(&TokenScope::CargoRead) {
        laravel::abort!(403);
    }
    Ok(Some(actor))
}

fn unauthorized() -> Response {
    Response::new("A Cargo read token is required.")
        .with_status(StatusCode::UNAUTHORIZED)
        .with_header("www-authenticate", "Cargo")
        .with_header("cache-control", "private, no-store")
}
