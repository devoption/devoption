use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::repositories::load_repository_detail;
use crate::models::{Repository, RepositoryPolicy, User};
use crate::support::git::branches::{self, Deletion};

#[laravel::input]
#[validate(authenticated)]
struct DeleteBranch {
    #[validate(required, max_length(120))]
    branch: String,
    #[validate(required, max_length(64))]
    expected_sha: String,
    #[serde(default)]
    confirm_unmerged: bool,
}

pub async fn index(actor: User, repository: Repository, host: &str, origin: &str) -> laravel::Result<Page> {
    actor.authorize(RepositoryPolicy::view, &repository).await?;
    let detail = load_repository_detail(&actor, &repository, host, origin).await?;
    let inventory = branches::list(repository.storage_key, &repository.default_branch).await?;
    Ok(inertia::render(
        "repositories/Branches",
        props! { repository => detail, inventory },
    ))
}

pub async fn destroy(actor: User, repository: Repository, request: Request) -> laravel::Result<Redirect> {
    actor.authorize(RepositoryPolicy::update, &repository).await?;
    let form: DeleteBranch = request.validate().await?;
    let require_merged = (!form.confirm_unmerged).then_some(repository.default_branch.as_str());
    let deletion = branches::delete(
        repository.storage_key,
        &repository.default_branch,
        &form.branch,
        &form.expected_sha,
        require_merged,
    )
    .await?;
    require_deleted(deletion)?;
    inertia::flash("toast", format!("Deleted branch {}.", form.branch))?;
    Ok(Redirect::to(format!("{}/-/branches", repository.url())))
}

pub(super) fn require_deleted(result: Deletion) -> laravel::Result<()> {
    match result {
        Deletion::Deleted => Ok(()),
        Deletion::Protected => invalid!(expected_sha => "That branch is protected or cannot be deleted here."),
        Deletion::Stale => {
            invalid!(expected_sha => "The branch changed or no longer exists. Refresh before trying again.")
        }
        Deletion::NotMerged => {
            invalid!(expected_sha => "The target does not contain this branch tip. Refresh and review before deleting.")
        }
        Deletion::Refused => {
            invalid!(expected_sha => "Git refused the deletion. Refresh to check the branch and try again.")
        }
    }
}
