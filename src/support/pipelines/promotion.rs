use std::path::Path;

use laravel::db;
use laravel::model::{create, update};

use crate::models::{
    CargoVersion, PipelineArtifact, PipelinePromotion, PipelineReleaseCursor, PipelineRun, PipelineTemplate,
    Repository, RepositoryRelease,
};
use crate::support::{cargo_registry, git, git_releases};

use super::{git_commit, git_output, git_tree, registry, worker};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Version(u64, u64, u64);

impl Version {
    fn parse(value: &str) -> Option<Self> {
        let mut fields = value.strip_prefix('v')?.split('.');
        fn number(value: &str) -> Option<u64> {
            if !value.bytes().all(|byte| byte.is_ascii_digit()) || (value.len() > 1 && value.starts_with('0')) {
                return None;
            }
            value.parse().ok()
        }
        let version = Self(
            number(fields.next()?)?,
            number(fields.next()?)?,
            number(fields.next()?)?,
        );
        fields.next().is_none().then_some(version)
    }

    fn bump(self, bump: Bump) -> Option<Self> {
        match bump {
            Bump::Major => Some(Self(self.0.checked_add(1)?, 0, 0)),
            Bump::Minor => Some(Self(self.0, self.1.checked_add(1)?, 0)),
            Bump::Patch => Some(Self(self.0, self.1, self.2.checked_add(1)?)),
        }
    }

    fn tag(self) -> String {
        format!("v{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Bump {
    Patch,
    Minor,
    Major,
}

pub fn valid_first_tag(tag: &str) -> bool {
    Version::parse(tag).is_some()
}

pub async fn promote(
    repository: &Repository,
    template: &PipelineTemplate,
    root: &Path,
    initial_tag: &str,
) -> laravel::Result<()> {
    let Some(template) = PipelineTemplate::find(template.id).await? else {
        return Ok(());
    };
    if !template.enabled || template.kind != repository.kind.key() {
        return Ok(());
    }
    let Some(mut cursor) =
        PipelineReleaseCursor::first_where(PipelineReleaseCursor::repository_id.eq(repository.id)).await?
    else {
        return Ok(());
    };
    let bare = git::bare_repo_path(repository.storage_key);
    let Some(head) = git_commit(&bare, "refs/heads/main").await? else {
        return Ok(());
    };
    if head == cursor.commit_sha {
        return Ok(());
    }
    let range = format!("{}..{head}", cursor.commit_sha);
    let output = git_output(&bare, &["rev-list", "--first-parent", "--reverse", &range], 128 * 1024).await?;
    let history = std::str::from_utf8(&output)?;
    let mut commits = history.lines().peekable();
    let base = commits.peek().map(|first| format!("{first}^1"));
    let base = if let Some(spec) = base {
        git_commit(&bare, &spec).await?
    } else {
        None
    };
    if base.as_deref() != Some(&cursor.commit_sha) {
        set_blocked(&cursor, "Main no longer descends from the recorded release checkpoint.").await?;
        return Ok(());
    }
    for commit in commits {
        let outcome = promote_one(
            repository,
            &template,
            root,
            &bare,
            &cursor.commit_sha,
            commit,
            initial_tag,
        )
        .await?;
        if let Some(reason) = outcome {
            set_blocked(&cursor, &reason).await?;
            break;
        }
        update!(PipelineReleaseCursor::query().filter(PipelineReleaseCursor::id.eq(cursor.id)) { commit_sha: commit, blocked_reason: None::<String> }).await?;
        cursor.commit_sha = commit.to_owned();
    }
    Ok(())
}

async fn set_blocked(cursor: &PipelineReleaseCursor, reason: &str) -> laravel::Result<()> {
    if cursor.blocked_reason.as_deref() != Some(reason) {
        update!(PipelineReleaseCursor::query().filter(PipelineReleaseCursor::id.eq(cursor.id)) { blocked_reason: reason }).await?;
    }
    Ok(())
}

async fn promote_one(
    repository: &Repository,
    template: &PipelineTemplate,
    root: &Path,
    bare: &Path,
    base: &str,
    commit: &str,
    initial_tag: &str,
) -> laravel::Result<Option<String>> {
    let existing = PipelinePromotion::first_where(
        PipelinePromotion::repository_id.eq(repository.id) & PipelinePromotion::commit_sha.eq(commit),
    )
    .await?;
    if existing.as_ref().is_some_and(|item| item.release_id.is_some()) {
        return Ok(None);
    }
    let tree = git_tree(bare, commit).await?;
    let candidate = if let Some(item) = &existing {
        PipelineRun::find(item.run_id).await?
    } else {
        PipelineRun::query()
            .filter(
                PipelineRun::repository_id.eq(repository.id)
                    & PipelineRun::tree_sha.eq(&tree)
                    & PipelineRun::kind.eq(&template.kind)
                    & PipelineRun::template_revision.eq(template.revision)
                    & PipelineRun::status.eq("passed"),
            )
            .order_by(PipelineRun::id.desc())
            .first()
            .await?
    };
    let Some(run) = candidate else {
        return Ok(Some(format!(
            "No passing branch pipeline matches the source tree of {} and template revision {}.",
            &commit[..12],
            template.revision
        )));
    };
    if run.status != "passed"
        || run.repository_id != repository.id
        || run.tree_sha != tree
        || run.kind != template.kind
        || run.template_revision != template.revision
        || run.image != template.image
    {
        return Ok(Some(
            "The selected release candidate no longer matches the active template and merged source.".into(),
        ));
    }
    let artifact = match verify_candidate(root, &run).await {
        Ok(artifact) => artifact,
        Err(error) => {
            tracing::warn!(run = run.id, %error, "Release evidence could not be verified");
            return Ok(Some(
                "The signed artifact or report could not be verified. No artifacts were promoted.".into(),
            ));
        }
    };
    let (tag, notes) = if let Some(item) = &existing {
        (item.tag_name.clone(), item.notes.clone())
    } else {
        let range = format!("{base}..{commit}");
        let bytes = git_output(
            bare,
            &[
                "log",
                "--no-show-signature",
                "--no-merges",
                "--format=%H%x00%B%x00",
                &range,
            ],
            1024 * 1024,
        )
        .await?;
        let log = std::str::from_utf8(&bytes)?;
        let Some((bump, notes)) = release_notes(log) else {
            return Ok(Some(
                "The merged changes include a non-Conventional Commit or no release notes could be generated.".into(),
            ));
        };
        let previous = previous_version(repository.id, bare, base).await?;
        let version = match previous {
            Some(version) => version.bump(bump),
            None => Version::parse(initial_tag),
        }
        .ok_or_else(|| laravel::Error::msg("Invalid or overflowing release version"))?;
        let tag = version.tag();
        let tag_ref = format!("refs/tags/{tag}");
        if git_commit(bare, &tag_ref).await?.is_some()
            || RepositoryRelease::query()
                .filter(RepositoryRelease::repository_id.eq(repository.id) & RepositoryRelease::tag_name.eq(&tag))
                .exists()
                .await?
        {
            return Ok(Some(format!(
                "Version {tag} already exists and is not owned by this promotion."
            )));
        }
        (tag, notes)
    };
    let cargo = if let Some(artifact) = artifact {
        let index = cargo_registry::index_url(&laravel::config().app.url, repository.organization_id);
        let entry = match cargo_registry::read_index_entry(
            registry::blob_path(root, &artifact.digest)?,
            artifact.digest.clone(),
            index,
        )
        .await
        {
            Ok(entry) => entry,
            Err(error) => {
                tracing::warn!(run = run.id, %error, "Package metadata could not be indexed");
                return Ok(Some(format!("The crate could not enter the Cargo registry: {error}")));
            }
        };
        if tag.strip_prefix('v') != Some(entry.vers.as_str()) {
            return Ok(Some(format!(
                "Crate {} is version {}, but this release requires {}. The tested package was not changed.",
                entry.name, entry.vers, tag,
            )));
        }
        let Some(package) = cargo_registry::claim_package(repository, &entry).await? else {
            return Ok(Some(
                "This crate name is already reserved by another package in this organization.".into(),
            ));
        };
        if CargoVersion::query()
            .filter(CargoVersion::cargo_package_id.eq(package.id) & CargoVersion::version.eq(&entry.vers))
            .exists()
            .await?
        {
            return Ok(Some(
                "This Cargo package version is already reserved and cannot be overwritten.".into(),
            ));
        }
        Some((package, entry, artifact))
    } else {
        None
    };
    let planned = if let Some(item) = existing {
        item
    } else {
        create!(PipelinePromotion {
            repository_id: repository.id,
            run_id: run.id,
            commit_sha: commit,
            tag_name: tag,
            notes
        })
        .await?
    };

    let tag_ref = format!("refs/tags/{}", planned.tag_name);
    let expected_missing = "0".repeat(commit.len());
    if git_releases::resolve_tag(repository.storage_key, &planned.tag_name)
        .await?
        .is_none()
    {
        let _ = git_releases::run(
            bare,
            &["update-ref", "--no-deref", &tag_ref, commit, &expected_missing],
            1024,
        )
        .await?;
    }
    if git_releases::resolve_tag(repository.storage_key, &planned.tag_name)
        .await?
        .as_ref()
        .is_none_or(|(object, target)| object != commit || target != commit)
    {
        return Ok(Some(format!(
            "Version tag {} does not point to the selected commit.",
            planned.tag_name
        )));
    }
    let docs = match git_releases::snapshot_docs(repository.storage_key, commit, "docs").await {
        Ok(docs) => Some(docs),
        Err(git_releases::DocumentationError::NotFound) => {
            git_releases::snapshot_docs(repository.storage_key, commit, "README.md")
                .await
                .ok()
        }
        Err(_) => None,
    };
    let existing_release = RepositoryRelease::query()
        .filter(RepositoryRelease::repository_id.eq(repository.id) & RepositoryRelease::tag_name.eq(&planned.tag_name))
        .exists()
        .await?;
    if existing_release {
        return Ok(Some(format!(
            "Version {} was manually published before promotion completed.",
            planned.tag_name
        )));
    }
    db::transaction(async |_| {
        let release = create!(RepositoryRelease {
            repository_id: repository.id, tag_name: &planned.tag_name, tag_object_sha: commit,
            commit_sha: commit, title: &planned.tag_name, notes: &planned.notes, documentation: docs,
        }).await?;
        if let Some((package, entry, artifact)) = &cargo {
            cargo_registry::publish(package, release.id, artifact, entry).await?;
        }
        update!(PipelinePromotion::query().filter(PipelinePromotion::id.eq(planned.id)) { release_id: Some(release.id) }).await?;
        Ok(())
    }).await?;
    Ok(None)
}

async fn previous_version(repo: u64, bare: &Path, base: &str) -> laravel::Result<Option<Version>> {
    #[derive(db::FromRow)]
    struct PriorVersion {
        tag_name: String,
        commit_sha: String,
    }
    let releases = db::query!("SELECT tag_name, commit_sha FROM repository_releases WHERE repository_id = {repo}")
        .select_as::<PriorVersion>()
        .await?;
    let mut versions = releases
        .into_iter()
        .filter_map(|release| Some((Version::parse(&release.tag_name)?, release.commit_sha)))
        .collect::<Vec<_>>();
    versions.sort_unstable_by_key(|(version, _)| std::cmp::Reverse(*version));
    for (version, sha) in versions {
        if git_releases::run(bare, &["merge-base", "--is-ancestor", &sha, base], 32)
            .await?
            .is_some()
        {
            return Ok(Some(version));
        }
    }
    Ok(None)
}

async fn verify_candidate(root: &Path, run: &PipelineRun) -> laravel::Result<Option<PipelineArtifact>> {
    let artifacts = PipelineArtifact::query()
        .filter(PipelineArtifact::run_id.eq(run.id))
        .get()
        .await?;
    for (role, _) in registry::required_outputs(&run.kind).chain(registry::SIGNED_OUTPUTS) {
        if !artifacts.iter().any(|artifact| artifact.role == role) {
            return Err(laravel::Error::msg("Required pipeline evidence is missing"));
        }
    }
    for artifact in &artifacts {
        registry::verify(root, &artifact.digest, artifact.byte_count).await?;
        if let Some(arch) = registry::package_architecture(&artifact.role)
            && registry::bundle_architecture(registry::blob_path(root, &artifact.digest)?).await? != Some(arch)
        {
            return Err(laravel::Error::msg(
                "Application bundle does not match its signed architecture role",
            ));
        }
    }
    let address = |role: &str| {
        registry::blob_path(
            root,
            &artifacts
                .iter()
                .find(|item| item.role == role)
                .expect("required evidence")
                .digest,
        )
    };
    let manifest = address("manifest")?;
    worker::verify_signature(&manifest, &address("signature")?, &address("signer")?).await?;
    let content: serde_json::Value = serde_json::from_slice(&tokio::fs::read(manifest).await?)?;
    let outputs = content["outputs"]
        .as_array()
        .ok_or_else(|| laravel::Error::msg("Invalid signed outputs"))?;
    if content["repository_id"] != run.repository_id
        || content["run_id"] != run.id
        || content["tree"] != run.tree_sha
        || content["commit"] != run.commit_sha
        || content["template_revision"] != run.template_revision
        || content["image"] != run.image
        || artifacts
            .iter()
            .filter(|item| !registry::SIGNED_OUTPUTS.iter().any(|(role, _)| *role == item.role))
            .any(|item| {
                !outputs.iter().any(|entry| {
                    entry["role"] == item.role
                        && entry["digest"] == item.digest
                        && entry["byte_count"] == item.byte_count
                })
            })
    {
        return Err(laravel::Error::msg(
            "Signed metadata does not match the pipeline artifacts",
        ));
    }
    Ok(artifacts
        .into_iter()
        .find(|artifact| artifact.role == "package" && run.kind == "laravel_rust_library"))
}

fn release_notes(log: &str) -> Option<(Bump, String)> {
    let mut fields = log.split('\0');
    let mut max = Bump::Patch;
    let mut notes = String::from("## Changes\n\n");
    let mut count = 0;
    while let Some(sha) = fields.next().map(str::trim).filter(|value| !value.is_empty()) {
        let message = fields.next()?;
        let (header, summary) = message.lines().next()?.split_once(": ")?;
        let kind = header.split(['(', '!']).next()?;
        if kind.is_empty() || !kind.bytes().all(|b| b.is_ascii_lowercase()) || summary.trim().is_empty() {
            return None;
        }
        let breaking = message.lines().skip(1).find_map(|line| {
            line.strip_prefix("BREAKING CHANGE: ")
                .or_else(|| line.strip_prefix("BREAKING-CHANGE: "))
        });
        if header.ends_with('!') || breaking.is_some() {
            max = Bump::Major;
        } else if kind == "feat" {
            max = max.max(Bump::Minor);
        }
        let text = format!("- {header}: {summary} (`{}`)\n", sha.get(..12)?);
        if notes.len() + text.len() < 7000 {
            notes.push_str(&text);
            if let Some(detail) = breaking {
                notes.push_str("  - Breaking change: ");
                notes.extend(detail.chars().take(240));
                notes.push('\n');
            }
        }
        count += 1;
    }
    (count > 0).then_some((max, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_highest_commit_signal_and_does_not_skip_maintenance() {
        let sha = "0123456789012345678901234567890123456789";
        let input = format!(
            "{sha}\0feat(api): add feature\n\0\n{sha}\0fix: correct bug\n\nBREAKING CHANGE: migrate clients\n\0\n"
        );
        let (bump, notes) = release_notes(&input).unwrap();
        assert_eq!(bump, Bump::Major);
        assert!(notes.contains("migrate clients"));
        assert_eq!(Version::parse("v1.2.3").unwrap().bump(bump).unwrap().tag(), "v2.0.0");
        assert_eq!(
            release_notes(&format!("{sha}\0docs: refresh guide\n\0")).unwrap().0,
            Bump::Patch
        );
        assert!(release_notes(&format!("{sha}\0not conventional\0")).is_none());
    }
}
