use std::fs::OpenOptions;
use std::time::Duration;

use laravel::console::{Console, command};

use crate::models::{PipelineTemplate, Repository};
use crate::support::pipelines;

/// Reconcile branch heads, run queued builds, and promote eligible main merges.
#[command("pipeline:work")]
pub async fn work(
    /// Initial version tag for repositories without a prior release, such as v0.1.0.
    #[arg(long)]
    first_tag: String,
    /// Perform one reconciliation and process at most one queued build.
    #[arg(long)]
    once: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    if !pipelines::valid_first_tag(&first_tag) {
        return Err(laravel::Error::msg("Use a first version such as v0.1.0"));
    }
    let settings = pipelines::Settings::load().await?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(settings.root.join("worker.lock"))?;
    lock.try_lock()
        .map_err(|_| laravel::Error::msg("The registry already has an active pipeline worker"))?;
    pipelines::recover_interrupted().await?;
    console.info("Pipeline worker started");
    loop {
        let templates = PipelineTemplate::query()
            .filter(PipelineTemplate::enabled.eq(true))
            .get()
            .await?;
        let repositories = Repository::query().get().await?;
        for repository in &repositories {
            if let Some(template) = templates.iter().find(|template| template.kind == repository.kind.key())
                && let Err(error) = pipelines::reconcile(repository, template).await
            {
                tracing::error!(repository = repository.id, %error, "Pipeline reconciliation failed");
            }
        }
        let worked = pipelines::work(&settings).await?;
        for repository in &repositories {
            if let Some(template) = templates.iter().find(|template| template.kind == repository.kind.key())
                && let Err(error) = pipelines::promote(repository, template, &settings.root, &first_tag).await
            {
                tracing::error!(repository = repository.id, %error, "Pipeline promotion failed");
            }
        }
        if once {
            return Ok(());
        }
        if !worked {
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }
}
