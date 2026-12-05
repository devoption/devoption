pub mod branches;

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use laravel::config::app::Environment;
use laravel::str::{self, Uuid};
use serde::Serialize;
use tokio::{fs, io::AsyncReadExt, process::Command, time::timeout};

use crate::models::RepositoryKind;

const MAX_BLOB_BYTES: usize = 512 * 1024;
const MAX_DIFF_BYTES: usize = 256 * 1024;
const MAX_DIFF_LINES: usize = 6000;
const GIT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchInfo {
    pub name: String,
    pub short_sha: String,
    pub subject: String,
    pub committed_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeEntry {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub mode: String,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlobView {
    pub path: String,
    pub name: String,
    pub size: usize,
    pub is_binary: bool,
    pub truncated: bool,
    pub content: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitInfo {
    pub sha: String,
    pub short_sha: String,
    pub subject: String,
    pub author_name: String,
    pub author_email: String,
    pub committed_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDiff {
    #[serde(flatten)]
    info: CommitInfo,
    parents: Vec<String>,
    #[serde(flatten)]
    preview: PatchPreview,
}

#[derive(Serialize)]
pub struct PatchPreview {
    patch: String,
    truncated: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchComparison {
    pub base_sha: String,
    pub source_sha: String,
    pub target_sha: String,
}

pub enum CompareBranches {
    Ready(BranchComparison),
    MissingSource,
    MissingTarget,
    Unrelated,
}

pub fn repositories_root() -> PathBuf {
    if laravel::config().app.env == Environment::Testing {
        std::env::temp_dir().join("devoption-test-repos")
    } else {
        std::env::current_dir().unwrap_or_default().join("storage/repositories")
    }
}

pub fn bare_repo_path(storage_key: Uuid) -> PathBuf {
    repositories_root().join(format!("{storage_key}.git"))
}

pub fn is_valid_branch_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 120
        && !trimmed.starts_with('-')
        && !trimmed.starts_with('/')
        && !trimmed.ends_with('/')
        && !trimmed.ends_with(".lock")
        && !trimmed.contains("..")
        && !trimmed.contains("//")
        && trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '/'))
}

pub fn is_valid_tree_path(path: &str) -> bool {
    if path.is_empty() {
        return true;
    }

    !path.starts_with('/')
        && !path.ends_with('/')
        && !path.contains('\0')
        && !path.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
}

pub async fn init_bare_repo(storage_key: Uuid, default_branch: &str) -> laravel::Result<PathBuf> {
    if !is_valid_branch_name(default_branch) {
        return Err(laravel::Error::msg("Invalid default branch name."));
    }

    let path = bare_repo_path(storage_key);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|err| laravel::Error::msg(format!("Failed to create repositories directory: {err}")))?;
    }

    run_git(
        None,
        &["init", "--bare", "--initial-branch", default_branch, path_str(&path)?],
    )
    .await?;

    Ok(path)
}

#[expect(
    clippy::too_many_arguments,
    reason = "Starter scaffolding needs repo and author metadata"
)]
pub async fn seed_starter_commit(
    storage_key: Uuid,
    default_branch: &str,
    repo_name: &str,
    repo_slug: &str,
    full_path: &str,
    kind: RepositoryKind,
    author_name: &str,
    author_email: &str,
) -> laravel::Result<()> {
    let bare_path = bare_repo_path(storage_key);
    let work_dir = std::env::temp_dir().join(format!("devoption-init-{}", str::uuid7()));
    fs::create_dir_all(&work_dir)
        .await
        .map_err(|err| laravel::Error::msg(format!("Failed to create temporary work directory: {err}")))?;

    let result = async {
        run_git(Some(&work_dir), &["init", "--initial-branch", default_branch]).await?;
        run_git(Some(&work_dir), &["config", "user.name", author_name]).await?;
        run_git(Some(&work_dir), &["config", "user.email", author_email]).await?;

        write_starter_files(&work_dir, repo_name, repo_slug, full_path, kind).await?;

        run_git(Some(&work_dir), &["add", "."]).await?;
        run_git(
            Some(&work_dir),
            &["commit", "-m", &format!("Initial {} scaffold", kind.label())],
        )
        .await?;
        run_git(
            Some(&work_dir),
            &[
                "push",
                path_str(&bare_path)?,
                &format!("HEAD:refs/heads/{default_branch}"),
            ],
        )
        .await?;

        Ok::<(), laravel::Error>(())
    }
    .await;

    let _ = fs::remove_dir_all(&work_dir).await;
    result
}

pub async fn delete_bare_repo(storage_key: Uuid) -> laravel::Result<()> {
    let path = bare_repo_path(storage_key);
    match fs::remove_dir_all(&path).await {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(laravel::Error::msg(format!(
            "Failed to remove repository storage: {err}"
        ))),
    }
}

pub async fn set_default_branch(storage_key: Uuid, branch: &str) -> laravel::Result<()> {
    if !is_valid_branch_name(branch) {
        return Err(laravel::Error::msg("Invalid default branch name."));
    }

    let path = bare_repo_path(storage_key);
    if !path.exists() {
        return Ok(());
    }

    run_git(Some(&path), &["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")]).await?;

    Ok(())
}

pub async fn list_branches(storage_key: Uuid) -> laravel::Result<Vec<BranchInfo>> {
    let path = bare_repo_path(storage_key);
    if !path.exists() {
        return Ok(Vec::new());
    }

    let output = run_git(
        Some(&path),
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname:short)\x1f%(objectname:short)\x1f%(subject)\x1f%(committerdate:iso-strict)",
            "refs/heads",
        ],
    )
    .await?;

    let mut branches = Vec::new();
    for line in output.lines() {
        let mut parts = line.split('\x1f');
        let Some(name) = parts.next() else { continue };
        if name.is_empty() {
            continue;
        }
        let short_sha = parts.next().unwrap_or_default().to_owned();
        let subject = parts.next().unwrap_or_default().to_owned();
        let committed_at = parts.next().unwrap_or_default().to_owned();

        branches.push(BranchInfo {
            name: name.to_owned(),
            short_sha,
            subject,
            committed_at,
        });
    }

    Ok(branches)
}

pub async fn list_tree(storage_key: Uuid, git_ref: &str, subpath: &str) -> laravel::Result<Option<Vec<TreeEntry>>> {
    if !is_valid_branch_name(git_ref) || !is_valid_tree_path(subpath) {
        return Ok(None);
    }

    let path = bare_repo_path(storage_key);
    if !path.exists() {
        return Ok(Some(Vec::new()));
    }

    let spec = if subpath.is_empty() {
        format!("refs/heads/{git_ref}")
    } else {
        format!("refs/heads/{git_ref}:{subpath}")
    };

    let output = match run_git(Some(&path), &["ls-tree", "-l", &spec]).await {
        Ok(out) => out,
        Err(_) => return Ok(None),
    };

    let mut entries = Vec::new();
    for line in output.lines() {
        let Some((meta, name)) = line.split_once('\t') else {
            continue;
        };
        let mut cols = meta.split_whitespace();
        let mode = cols.next().unwrap_or_default().to_owned();
        let kind = cols.next().unwrap_or_default().to_owned();
        let _oid = cols.next();
        let size = cols.next().and_then(|value| value.parse::<u64>().ok());

        let entry_path = if subpath.is_empty() {
            name.to_owned()
        } else {
            format!("{subpath}/{name}")
        };

        entries.push(TreeEntry {
            name: name.to_owned(),
            path: entry_path,
            kind,
            mode,
            size,
        });
    }

    entries.sort_by(|left, right| {
        let left_is_tree = left.kind == "tree";
        let right_is_tree = right.kind == "tree";
        right_is_tree
            .cmp(&left_is_tree)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });

    Ok(Some(entries))
}

pub async fn read_blob(storage_key: Uuid, git_ref: &str, file_path: &str) -> laravel::Result<Option<BlobView>> {
    if !is_valid_branch_name(git_ref) || file_path.is_empty() || !is_valid_tree_path(file_path) {
        return Ok(None);
    }

    let path = bare_repo_path(storage_key);
    if !path.exists() {
        return Ok(None);
    }

    let spec = format!("refs/heads/{git_ref}:{file_path}");
    let kind_check = match run_git(Some(&path), &["cat-file", "-t", &spec]).await {
        Ok(out) => out.trim().to_owned(),
        Err(_) => return Ok(None),
    };
    if kind_check != "blob" {
        return Ok(None);
    }

    let raw = match run_git_bytes(Some(&path), &["cat-file", "-p", &spec]).await {
        Ok(bytes) => bytes,
        Err(_) => return Ok(None),
    };

    let size = raw.len();
    let sample_len = size.min(8192);
    let is_binary = raw[..sample_len].contains(&0);

    let (content, truncated) = if is_binary {
        (None, false)
    } else if size > MAX_BLOB_BYTES {
        (Some(String::from_utf8_lossy(&raw[..MAX_BLOB_BYTES]).into_owned()), true)
    } else {
        (Some(String::from_utf8_lossy(&raw).into_owned()), false)
    };

    let name = file_path.rsplit('/').next().unwrap_or(file_path).to_owned();

    Ok(Some(BlobView {
        path: file_path.to_owned(),
        name,
        size,
        is_binary,
        truncated,
        content,
    }))
}

pub async fn list_commits(storage_key: Uuid, git_ref: &str, limit: usize) -> laravel::Result<Vec<CommitInfo>> {
    if !is_valid_branch_name(git_ref) {
        return Ok(Vec::new());
    }

    let path = bare_repo_path(storage_key);
    if !path.exists() {
        return Ok(Vec::new());
    }

    let limit_arg = limit.clamp(1, 100).to_string();
    let ref_spec = format!("refs/heads/{git_ref}");
    let output = match run_git(
        Some(&path),
        &[
            "log",
            "-n",
            &limit_arg,
            "--format=%H%x1f%h%x1f%s%x1f%an%x1f%ae%x1f%cI",
            &ref_spec,
            "--",
        ],
    )
    .await
    {
        Ok(out) => out,
        Err(_) => return Ok(Vec::new()),
    };

    let mut commits = Vec::new();
    for line in output.lines() {
        let mut parts = line.split('\x1f');
        let Some(sha) = parts.next() else { continue };
        if sha.is_empty() {
            continue;
        }
        commits.push(CommitInfo {
            sha: sha.to_owned(),
            short_sha: parts.next().unwrap_or_default().to_owned(),
            subject: parts.next().unwrap_or_default().to_owned(),
            author_name: parts.next().unwrap_or_default().to_owned(),
            author_email: parts.next().unwrap_or_default().to_owned(),
            committed_at: parts.next().unwrap_or_default().to_owned(),
        });
    }

    Ok(commits)
}

pub async fn read_commit_diff(storage_key: Uuid, sha: &str) -> laravel::Result<Option<CommitDiff>> {
    if !is_object_id(sha) {
        return Ok(None);
    }

    let path = bare_repo_path(storage_key);
    if !path.is_dir() {
        return Ok(None);
    }

    let Some(metadata) = run_bounded(
        &path,
        &[
            "show",
            "--no-patch",
            "--format=format:%H%x00%h%x00%P%x00%an%x00%ae%x00%cI%x00%s",
            sha,
            "--",
        ],
        64 * 1024,
    )
    .await?
    else {
        return Ok(None);
    };
    let decoded = String::from_utf8_lossy(&metadata.bytes);
    let mut parts = decoded.splitn(7, '\0');
    let (Some(hash), Some(short), Some(parents), Some(author), Some(email), Some(date), Some(subject)) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return Ok(None);
    };
    if hash != sha {
        return Ok(None);
    }

    // Don't expose dangling objects or objects reachable only through internal refs.
    let refs = run_bounded(
        &path,
        &[
            "for-each-ref",
            "--count=1",
            "--format=%(refname)",
            &format!("--contains={sha}"),
            "refs/heads",
            "refs/tags",
        ],
        1024,
    )
    .await?;
    if !refs.is_some_and(|refs| !refs.bytes.is_empty()) {
        return Ok(None);
    }

    let parents: Vec<String> = parents.split_ascii_whitespace().map(str::to_owned).collect();
    let preview = read_patch(&path, parents.first().map(String::as_str), sha).await?;
    Ok(Some(CommitDiff {
        info: CommitInfo {
            sha: hash.to_owned(),
            short_sha: short.to_owned(),
            author_name: author.to_owned(),
            author_email: email.to_owned(),
            committed_at: date.to_owned(),
            subject: subject.to_owned(),
        },
        parents,
        preview,
    }))
}

pub async fn compare_branches(storage_key: Uuid, source: &str, target: &str) -> laravel::Result<CompareBranches> {
    let path = bare_repo_path(storage_key);
    let Some(source_sha) = resolve_branch(&path, source).await? else {
        return Ok(CompareBranches::MissingSource);
    };
    let Some(target_sha) = resolve_branch(&path, target).await? else {
        return Ok(CompareBranches::MissingTarget);
    };
    let Some(base_sha) = read_object_id(&path, &["merge-base", &target_sha, &source_sha]).await? else {
        return Ok(CompareBranches::Unrelated);
    };
    Ok(CompareBranches::Ready(BranchComparison {
        base_sha,
        source_sha,
        target_sha,
    }))
}

pub async fn read_branch_patch(storage_key: Uuid, comparison: &BranchComparison) -> laravel::Result<PatchPreview> {
    read_patch(
        &bare_repo_path(storage_key),
        Some(&comparison.base_sha),
        &comparison.source_sha,
    )
    .await
}

async fn resolve_branch(path: &Path, branch: &str) -> laravel::Result<Option<String>> {
    if !is_valid_branch_name(branch) || !path.is_dir() {
        return Ok(None);
    }
    read_object_id(
        path,
        &["show-ref", "--verify", "--hash", "--", &format!("refs/heads/{branch}")],
    )
    .await
}

async fn read_object_id(path: &Path, args: &[&str]) -> laravel::Result<Option<String>> {
    let Some(output) = run_bounded(path, args, 1024).await? else {
        return Ok(None);
    };
    let oid = std::str::from_utf8(&output.bytes).unwrap_or_default().trim_end();
    Ok(is_object_id(oid).then(|| oid.to_owned()))
}

fn is_object_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

async fn read_patch(path: &Path, base: Option<&str>, head: &str) -> laravel::Result<PatchPreview> {
    let mut args = vec![
        "diff-tree",
        "--root",
        "--patch",
        "--no-commit-id",
        "--no-renames",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "-r",
    ];
    args.extend(base);
    args.extend([head, "--"]);
    let mut patch = run_bounded(path, &args, MAX_DIFF_BYTES)
        .await?
        .ok_or_else(|| laravel::Error::msg("Could not read the Git diff."))?;
    if let Some((end, _)) = patch
        .bytes
        .iter()
        .enumerate()
        .filter(|(_, b)| **b == b'\n')
        .nth(MAX_DIFF_LINES - 1)
        && end + 1 < patch.bytes.len()
    {
        patch.bytes.truncate(end + 1);
        patch.truncated = true;
    }
    Ok(PatchPreview {
        patch: String::from_utf8_lossy(&patch.bytes).into_owned(),
        truncated: patch.truncated,
    })
}

pub(super) struct GitOutput {
    pub bytes: Vec<u8>,
    pub truncated: bool,
}

pub(super) async fn run_bounded(path: &Path, args: &[&str], max_bytes: usize) -> laravel::Result<Option<GitOutput>> {
    let mut child = Command::new("git")
        .args(["--no-replace-objects", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .current_dir(path)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| laravel::Error::msg("Git output is unavailable."))?;
    timeout(GIT_TIMEOUT, async {
        let mut bytes = Vec::new();
        stdout.take(max_bytes as u64 + 1).read_to_end(&mut bytes).await?;
        if bytes.len() > max_bytes {
            bytes.truncate(max_bytes);
            child.kill().await?;
            return Ok(Some(GitOutput { bytes, truncated: true }));
        }
        let status = child.wait().await?;
        Ok(status.success().then_some(GitOutput {
            bytes,
            truncated: false,
        }))
    })
    .await
    .map_err(|_| laravel::Error::msg("Git command timed out."))?
}

async fn write_starter_files(
    dir: &Path,
    repo_name: &str,
    repo_slug: &str,
    full_path: &str,
    kind: RepositoryKind,
) -> laravel::Result<()> {
    let crate_slug = sanitize_cargo_package_name(repo_slug);
    let crate_ident = crate_slug.replace('-', "_");

    let gitignore = "/target\n/node_modules\n/public/build\n/public/hot\n.env\n";
    write_file(dir, ".gitignore", gitignore).await?;

    match kind {
        RepositoryKind::LaravelRustApp => {
            let cargo_toml = format!(
                r#"[package]
name = "{crate_slug}"
version = "0.1.0"
edition = "2024"
publish = false

[lib]
name = "app"

[dependencies]
laravel-rust = {{ version = "0.1", features = ["database-postgres"] }}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
tokio = {{ version = "1", features = ["macros"] }}
tracing = "0.1"
"#
            );

            let lib_rs = "pub mod app;\npub mod routes;\n";
            let main_rs = "use app::app;\n\n#[tokio::main]\nasync fn main() -> laravel::Result<()> {\n    app::create().run().await\n}\n";
            let app_rs = "use laravel::Application;\nuse laravel::foundation::ApplicationBuilder;\n\nuse crate::routes;\n\npub fn configure() -> ApplicationBuilder {\n    Application::configure().with_routing(|routing, _| {\n        routing.web(routes::web::routes).health(\"/up\");\n    })\n}\n\npub fn create() -> Application {\n    configure().create()\n}\n";
            let routes_mod = "pub mod web;\n";
            let routes_web = format!(
                "use laravel::prelude::*;\n\npub fn routes(route: &mut Router) {{\n    route.get(\"/\", async || \"Welcome to {repo_name}\");\n}}\n"
            );
            let readme = format!(
                "# {repo_name}\n\nA Laravel for Rust web application.\n\n## Clone\n\n```sh\ngit clone git@lab.test:{full_path}.git\ncd {repo_slug}\ncargo run -- serve\n```\n"
            );

            write_file(dir, "Cargo.toml", &cargo_toml).await?;
            write_file(dir, "src/lib.rs", lib_rs).await?;
            write_file(dir, "src/main.rs", main_rs).await?;
            write_file(dir, "src/app.rs", app_rs).await?;
            write_file(dir, "src/routes/mod.rs", routes_mod).await?;
            write_file(dir, "src/routes/web.rs", &routes_web).await?;
            write_file(dir, "README.md", &readme).await?;
        }
        RepositoryKind::LaravelRustLibrary => {
            let cargo_toml = format!(
                r#"[package]
name = "{crate_slug}"
version = "0.1.0"
edition = "2024"

[dependencies]
laravel-rust = "0.1"
serde = {{ version = "1", features = ["derive"] }}
thiserror = "2"
"#
            );

            let lib_rs = format!(
                r#"//! `{crate_slug}` — reusable Cargo library for Laravel for Rust applications.

pub fn version() -> &'static str {{
    env!("CARGO_PKG_VERSION")
}}

#[cfg(test)]
mod tests {{
    use super::*;

    #[test]
    fn reports_crate_version() {{
        assert!(!version().is_empty());
    }}
}}
"#
            );

            let readme = format!(
                "# {repo_name}\n\nA Cargo library crate for Laravel for Rust applications.\n\n## Usage\n\nAdd to your application's `Cargo.toml`:\n\n```toml\n[dependencies]\n{crate_slug} = {{ git = \"ssh://git@lab.test/{full_path}.git\" }}\n```\n\n```rust\nlet v = {crate_ident}::version();\n```\n"
            );

            write_file(dir, "Cargo.toml", &cargo_toml).await?;
            write_file(dir, "src/lib.rs", &lib_rs).await?;
            write_file(dir, "README.md", &readme).await?;
        }
    }

    Ok(())
}

fn sanitize_cargo_package_name(slug: &str) -> String {
    let mut name: String = slug
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();

    name = name.trim_matches(|ch: char| ch == '-' || ch == '_').to_owned();
    if name.is_empty() || name.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        format!("pkg-{name}")
    } else {
        name
    }
}

async fn write_file(base: &Path, relative: &str, contents: &str) -> laravel::Result<()> {
    let target = base.join(relative);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|err| laravel::Error::msg(format!("Failed to create directory: {err}")))?;
    }
    fs::write(&target, contents)
        .await
        .map_err(|err| laravel::Error::msg(format!("Failed to write file {relative}: {err}")))
}

fn path_str(path: &Path) -> laravel::Result<&str> {
    path.to_str()
        .ok_or_else(|| laravel::Error::msg("Repository path is not valid UTF-8."))
}

async fn run_git(cwd: Option<&Path>, args: &[&str]) -> laravel::Result<String> {
    let bytes = run_git_bytes(cwd, args).await?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

async fn run_git_bytes(cwd: Option<&Path>, args: &[&str]) -> laravel::Result<Vec<u8>> {
    let mut cmd = Command::new("git");
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.args(args);
    // Keep git completely non-interactive and isolated from user global templates/hooks.
    cmd.env("GIT_TERMINAL_PROMPT", "0");

    let output = cmd
        .output()
        .await
        .map_err(|err| laravel::Error::msg(format!("Failed to execute git: {err}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(laravel::Error::msg(format!("git command failed: {}", stderr.trim())));
    }

    Ok(output.stdout)
}
