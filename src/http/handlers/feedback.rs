use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::models::{FeedbackKey, Idea, Organization, Project, ProjectPolicy, User};

const PREFIX: &str = "dof_";

#[laravel::input]
#[validate(authenticated)]
pub struct NewKey {
    #[validate(required, max_length(80))]
    name: String,
    #[validate(min_value(1), max_value(365))]
    expires_in_days: Option<i64>,
}

#[laravel::input]
#[validate(anyone)]
struct FeedbackInput {
    #[validate(required, max_length(160))]
    title: String,
    #[validate(max_length(8000))]
    description: Option<String>,
    #[validate(max_length(16))]
    kind: Option<String>,
}

fn key_hash(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

fn valid_key(key: &FeedbackKey) -> bool {
    key.revoked_at.is_none() && key.expires_at > laravel::now().timestamp()
}

async fn authorized_project(actor: &User, project_id: u64) -> laravel::Result<Project> {
    let project = Project::find(project_id).await?.or_abort(404)?;
    actor.authorize(ProjectPolicy::update, &project).await?;
    Ok(project)
}

fn key_page(project: u64) -> String {
    format!("/ideas/feedback-keys/{project}")
}

pub async fn index(
    Authenticated(actor): Authenticated<User>,
    Params(project_id): Params<u64>,
) -> laravel::Result<Page> {
    let project = authorized_project(&actor, project_id).await?;
    let organization = Organization::find(project.organization_id).await?.or_abort(404)?;
    let keys = FeedbackKey::query()
        .filter(FeedbackKey::project_id.eq(project_id))
        .order_by(FeedbackKey::id.desc())
        .get()
        .await?;
    let keys: Vec<_> = keys
        .into_iter()
        .map(|key| {
            json!({
                "id": key.id, "name": key.name, "prefix": key.prefix,
                "expiresAt": key.expires_at.to_string(), "revoked": key.revoked_at.is_some(),
                "active": valid_key(&key),
            })
        })
        .collect();
    Ok(inertia::render(
        "ideas/FeedbackKeys",
        props! {
            projectId => project.id, projectUrl => project.url(&organization), projectName => project.name,
            intakeUrl => format!("{}/api/v1/projects/{project_id}/feedback", laravel::config().app.url.trim_end_matches('/')),
            keys,
        },
    ))
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Params(project_id): Params<u64>,
    Valid(form): Valid<NewKey>,
) -> laravel::Result<Redirect> {
    authorized_project(&actor, project_id).await?;
    let secret = format!("{PREFIX}{}", laravel::str::random(48));
    let hash = key_hash(&secret);
    let expires_at = laravel::now()
        .plus(form.expires_in_days.unwrap_or(90).days())
        .timestamp();
    create!(FeedbackKey {
        project_id,
        created_by: Some(actor.id),
        name: form.name,
        prefix: &secret[..12],
        secret_hash: hash,
        expires_at,
    })
    .await?;
    inertia::flash("feedbackKey", &secret)?;
    Ok(Redirect::to(key_page(project_id)))
}

pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    Params((project_id, key_id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    authorized_project(&actor, project_id).await?;
    let key = FeedbackKey::first_where(FeedbackKey::project_id.eq(project_id) & FeedbackKey::id.eq(key_id))
        .await?
        .or_abort(404)?;
    update!(FeedbackKey::query().filter(FeedbackKey::id.eq(key.id) & FeedbackKey::revoked_at.is_null()) {
        revoked_at: Some(laravel::now().timestamp()),
    })
    .await?;
    Ok(Redirect::to(key_page(project_id)))
}

pub async fn intake(Params(project_id): Params<u64>, request: Request) -> laravel::Result<Response> {
    let Some(secret) = request.bearer_token() else {
        return Ok(unauthorized());
    };
    if secret.len() != PREFIX.len() + 48
        || !secret
            .strip_prefix(PREFIX)
            .is_some_and(|value| value.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    {
        return Ok(unauthorized());
    }
    let hash = key_hash(secret);
    let Some(key) =
        FeedbackKey::first_where(FeedbackKey::project_id.eq(project_id) & FeedbackKey::secret_hash.eq(hash))
            .await?
            .filter(valid_key)
    else {
        return Ok(unauthorized());
    };

    let throttle = format!("feedback-key:{}", key.id);
    let limit = Limit::per_minute(60);
    rate_limit::check(&throttle, limit).await??;
    rate_limit::hit(&throttle, limit).await?;

    let intake_id = request.header("Idempotency-Key").map(str::to_owned);
    if intake_id.as_ref().is_some_and(|value| {
        value.is_empty() || value.len() > 128 || !value.bytes().all(|byte| byte.is_ascii_graphic())
    }) {
        invalid!(idempotency_key => "Use 1 to 128 printable characters without spaces.");
    }
    let form: FeedbackInput = request.validate().await?;
    let kind = form.kind.as_deref().unwrap_or("feedback");
    if !matches!(kind, "bug" | "feature" | "feedback") {
        invalid!(kind => "Choose bug, feature, or feedback.");
    }

    laravel::db::transaction(async |_| {
        let active = FeedbackKey::query()
            .filter(FeedbackKey::id.eq(key.id) & FeedbackKey::project_id.eq(project_id))
            .lock_for_update()
            .first()
            .await?
            .is_some_and(|live| valid_key(&live));
        if !active {
            return Ok(unauthorized());
        }
        if let Some(intake_id) = &intake_id
            && let Some(prior) =
                Idea::first_where(Idea::feedback_key_id.eq(key.id) & Idea::intake_id.eq(intake_id)).await?
        {
            return Ok(intake_result(prior.id, StatusCode::OK));
        }
        let project = Project::find(project_id).await?.or_abort(404)?;
        let idea = create!(Idea {
            organization_id: Some(project.organization_id),
            project_id: Some(project.id),
            feedback_key_id: Some(key.id),
            intake_id: &intake_id,
            title: &form.title,
            description: &form.description,
            kind,
            status: "open",
        })
        .await?;
        Ok(intake_result(idea.id, StatusCode::CREATED))
    })
    .await
}

fn intake_result(id: u64, status: StatusCode) -> Response {
    Json(json!({ "id": id }))
        .into_response()
        .with_status(status)
        .with_header("cache-control", "no-store")
}

fn unauthorized() -> Response {
    Json(json!({ "message": "A valid project feedback key is required." }))
        .into_response()
        .with_status(StatusCode::UNAUTHORIZED)
        .with_header("www-authenticate", "Bearer")
        .with_header("cache-control", "no-store")
}
