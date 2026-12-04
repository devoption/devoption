use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::PipelineTemplate;
use crate::support::pipelines;

#[laravel::input]
#[validate(authenticated)]
pub struct TemplateForm {
    #[validate(required, max_length(255))]
    image: String,
    enabled: bool,
    timeout_seconds: i32,
    revision: i64,
}

pub async fn index() -> laravel::Result<Page> {
    let templates = PipelineTemplate::query().get().await?;
    let templates = pipelines::KINDS.map(|kind| {
        let template = templates.iter().find(|template| template.kind == kind);
        serde_json::json!({
            "kind": kind,
            "image": template.map(|template| template.image.as_str()).unwrap_or_default(),
            "enabled": template.is_some_and(|template| template.enabled),
            "timeoutSeconds": template.map(|template| template.timeout_seconds).unwrap_or(1800),
            "revision": template.map(|template| template.revision).unwrap_or_default(),
        })
    });
    Ok(inertia::render("admin/Pipelines", props! { templates }))
}

pub async fn update_template(
    Params(kind): Params<String>,
    Valid(form): Valid<TemplateForm>,
) -> laravel::Result<Redirect> {
    if !pipelines::KINDS.contains(&kind.as_str()) {
        laravel::abort!(404);
    }
    if !pipelines::valid_image(&form.image) {
        invalid!(image => "Enter a preloaded image ID or an OCI reference pinned by sha256 digest.");
    }
    if !(60..=7200).contains(&form.timeout_seconds) {
        invalid!(timeout_seconds => "Use a timeout between 60 and 7200 seconds.");
    }
    let template = PipelineTemplate::first_where(PipelineTemplate::kind.eq(&kind)).await?;
    if let Some(template) = template {
        if form.revision != template.revision {
            invalid!(image => "The template changed. Reload before saving.");
        }
        if template.image != form.image
            || template.enabled != form.enabled
            || template.timeout_seconds != form.timeout_seconds
        {
            let changed = update!(PipelineTemplate::query().filter(PipelineTemplate::id.eq(template.id) & PipelineTemplate::revision.eq(template.revision)) {
                image: form.image, enabled: form.enabled, timeout_seconds: form.timeout_seconds, revision: template.revision + 1,
            }).await?;
            if changed != 1 {
                invalid!(image => "The template changed. Reload before saving.");
            }
        }
    } else {
        if form.revision != 0 {
            invalid!(image => "The template changed. Reload before saving.");
        }
        match create!(PipelineTemplate {
            kind,
            image: form.image,
            enabled: form.enabled,
            timeout_seconds: form.timeout_seconds,
            revision: 1_i64
        })
        .await
        {
            Ok(_) => (),
            Err(error) if laravel::db::is_unique_violation(&error) => {
                invalid!(image => "The template changed. Reload before saving.")
            }
            Err(error) => return Err(error),
        }
    }
    inertia::flash("toast", "Saved pipeline template.")?;
    Ok(Redirect::to("/admin/pipelines"))
}
