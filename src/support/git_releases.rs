use std::{path::Path, process::Stdio, time::Duration};

use laravel::str::Uuid;
use serde::Serialize;
use tokio::{io::AsyncReadExt, process::Command, time::timeout};

use crate::models::{ReleaseDocument, ReleaseDocumentation};
use crate::support::git::{bare_repo_path, is_valid_tree_path};

pub const REF_LIST_LIMIT: usize = 200;
const MAX_REF_BYTES: usize = 160;
const MAX_DOC_FILES: usize = 64;
const MAX_DOC_BYTES: usize = 128 * 1024;
const MAX_TOTAL_DOC_BYTES: usize = 512 * 1024;
const MAX_DOC_PATH_BYTES: usize = 240;
const GIT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub name: String,
    pub object_sha: String,
    pub commit_sha: Option<String>,
    pub annotated: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchHead {
    pub name: String,
    pub commit_sha: String,
}

pub enum TagCreation {
    Created,
    InvalidName,
    BranchChanged,
    AlreadyExists,
    RefConflict,
}

pub async fn tags(storage_key: Uuid) -> laravel::Result<(Vec<Tag>, bool)> {
    let path = bare_repo_path(storage_key);
    let output = list_refs(
        &path,
        "refs/tags/",
        "%(refname:lstrip=2)%09%(objectname)%09%(objecttype)%09%(*objectname)%09%(*objecttype)",
        REF_LIST_LIMIT + 1,
    )
    .await?;
    let has_more = ref_lines(&output).count() > REF_LIST_LIMIT;
    let mut tags = Vec::new();
    for line in ref_lines(&output)
        .take(REF_LIST_LIMIT)
        .filter_map(|line| std::str::from_utf8(line).ok())
    {
        let mut cols = line.split('\t');
        let (Some(name), Some(object), Some(kind), Some(peeled), Some(peeled_kind)) =
            (cols.next(), cols.next(), cols.next(), cols.next(), cols.next())
        else {
            continue;
        };
        if !valid_ref_label(name) || !is_object_id(object) {
            continue;
        }
        let commit_sha = match (kind, peeled_kind) {
            ("commit", _) => Some(object.to_owned()),
            ("tag", "commit") if is_object_id(peeled) => Some(peeled.to_owned()),
            _ => None,
        };
        tags.push(Tag {
            name: name.to_owned(),
            object_sha: object.to_owned(),
            commit_sha,
            annotated: kind == "tag",
        });
    }
    Ok((tags, has_more))
}

pub async fn branch_heads(storage_key: Uuid) -> laravel::Result<Vec<BranchHead>> {
    let output = list_refs(
        &bare_repo_path(storage_key),
        "refs/heads/",
        "%(refname:lstrip=2)%09%(objectname)",
        REF_LIST_LIMIT,
    )
    .await?;
    Ok(ref_lines(&output)
        .filter_map(|line| {
            let line = std::str::from_utf8(line).ok()?;
            let (name, sha) = line.split_once('\t')?;
            (valid_ref_label(name) && is_object_id(sha)).then(|| BranchHead {
                name: name.to_owned(),
                commit_sha: sha.to_owned(),
            })
        })
        .collect())
}

pub async fn create_tag(storage_key: Uuid, name: &str, branch: &str, commit: &str) -> laravel::Result<TagCreation> {
    let path = bare_repo_path(storage_key);
    let tag_ref = format!("refs/tags/{name}");
    if !valid_ref_label(name) || run(&path, &["check-ref-format", &tag_ref], 1024).await?.is_none() {
        return Ok(TagCreation::InvalidName);
    }
    if !valid_ref_label(branch)
        || !is_object_id(commit)
        || ref_object(&path, &format!("refs/heads/{branch}")).await?.as_deref() != Some(commit)
    {
        return Ok(TagCreation::BranchChanged);
    }

    // An all-zero old value lets Git create the ref atomically, even when a push races this request.
    let missing = "0".repeat(commit.len());
    if run(&path, &["update-ref", "--no-deref", &tag_ref, commit, &missing], 1024)
        .await?
        .is_some()
    {
        return Ok(TagCreation::Created);
    }
    if ref_object(&path, &tag_ref).await?.is_some() {
        return Ok(TagCreation::AlreadyExists);
    }
    Ok(TagCreation::RefConflict)
}

pub async fn resolve_tag(storage_key: Uuid, name: &str) -> laravel::Result<Option<(String, String)>> {
    if !valid_ref_label(name) {
        return Ok(None);
    }
    let path = bare_repo_path(storage_key);
    let Some(object) = ref_object(&path, &format!("refs/tags/{name}")).await? else {
        return Ok(None);
    };
    let Some(commit) = oid_output(
        run(
            &path,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{object}^{{commit}}"),
            ],
            1024,
        )
        .await?,
    ) else {
        return Ok(None);
    };
    Ok(Some((object, commit)))
}

#[derive(Debug, thiserror::Error)]
pub enum DocumentationError {
    #[error("Enter a relative path to a documentation folder or text file.")]
    InvalidPath,
    #[error("No Markdown or text files were found at this path in the selected commit.")]
    NotFound,
    #[error("Use at most 64 documentation files, each up to 128 KiB and 512 KiB in total.")]
    TooLarge,
    #[error("Documentation files must be UTF-8 text.")]
    InvalidText,
    #[error("Could not read the documentation from this commit. Try again or choose a smaller folder.")]
    Unavailable,
}

pub async fn snapshot_docs(
    storage_key: Uuid,
    commit: &str,
    source_path: &str,
) -> Result<ReleaseDocumentation, DocumentationError> {
    let source_path = source_path.trim_end_matches('/');
    if !valid_doc_path(source_path) || !is_object_id(commit) {
        return Err(DocumentationError::InvalidPath);
    }
    let path = bare_repo_path(storage_key);
    let files = timeout(Duration::from_secs(12), read_docs(&path, commit, source_path))
        .await
        .map_err(|_| DocumentationError::Unavailable)??;
    Ok(ReleaseDocumentation {
        source_path: source_path.to_owned(),
        files,
    })
}

async fn read_docs(path: &Path, commit: &str, source_path: &str) -> Result<Vec<ReleaseDocument>, DocumentationError> {
    use DocumentationError::{InvalidPath, InvalidText, NotFound, TooLarge, Unavailable};

    let tree = run(
        path,
        &[
            "--literal-pathspecs",
            "ls-tree",
            "-r",
            "-l",
            "-z",
            "--full-tree",
            commit,
            "--",
            source_path,
        ],
        256 * 1024,
    )
    .await
    .map_err(|_| Unavailable)?
    .ok_or(Unavailable)?;
    let mut entries = Vec::new();
    let mut total = 0_usize;
    for entry in tree.split(|b| *b == 0).filter(|entry| !entry.is_empty()) {
        let Some((meta, file)) = std::str::from_utf8(entry).ok().and_then(|entry| entry.split_once('\t')) else {
            continue;
        };
        let Some(ext) = file.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase()) else {
            continue;
        };
        if !matches!(ext.as_str(), "md" | "markdown" | "txt") {
            continue;
        }
        let mut cols = meta.split_whitespace();
        let (Some(mode), Some("blob"), Some(oid), Some(size)) = (cols.next(), cols.next(), cols.next(), cols.next())
        else {
            continue;
        };
        if !matches!(mode, "100644" | "100755") {
            continue;
        }
        if !valid_doc_path(file) {
            return Err(InvalidPath);
        }
        let size = size.parse::<usize>().map_err(|_| TooLarge)?;
        total = total.saturating_add(size);
        if size > MAX_DOC_BYTES || total > MAX_TOTAL_DOC_BYTES || entries.len() == MAX_DOC_FILES {
            return Err(TooLarge);
        }
        if !is_object_id(oid) {
            return Err(Unavailable);
        }
        entries.push((file, oid, size));
    }
    if entries.is_empty() {
        return Err(NotFound);
    }

    let mut files = Vec::with_capacity(entries.len());
    for (file, oid, size) in entries {
        let bytes = run(path, &["cat-file", "blob", oid], size)
            .await
            .map_err(|_| Unavailable)?
            .ok_or(Unavailable)?;
        if bytes.len() != size || bytes.contains(&0) {
            return Err(InvalidText);
        }
        files.push(ReleaseDocument {
            path: file.to_owned(),
            content: String::from_utf8(bytes).map_err(|_| InvalidText)?,
        });
    }
    Ok(files)
}

fn valid_doc_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= MAX_DOC_PATH_BYTES
        && !path.chars().any(char::is_control)
        && is_valid_tree_path(path)
}

fn valid_ref_label(name: &str) -> bool {
    !name.is_empty() && name.len() <= MAX_REF_BYTES && !name.starts_with('-') && !name.chars().any(char::is_control)
}

fn is_object_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn oid_output(output: Option<Vec<u8>>) -> Option<String> {
    let value = String::from_utf8(output?).ok()?;
    let oid = value.trim_end_matches('\n');
    is_object_id(oid).then(|| oid.to_owned())
}

async fn ref_object(path: &Path, full_ref: &str) -> laravel::Result<Option<String>> {
    Ok(oid_output(
        run(path, &["show-ref", "--verify", "--hash", "--", full_ref], 1024).await?,
    ))
}

fn ref_lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.split(|byte| *byte == b'\n').filter(|line| !line.is_empty())
}

async fn list_refs(path: &Path, prefix: &str, format: &str, limit: usize) -> laravel::Result<Vec<u8>> {
    run(
        path,
        &[
            "for-each-ref",
            "--sort=-creatordate",
            &format!("--count={limit}"),
            &format!("--format={format}"),
            prefix,
        ],
        256 * 1024,
    )
    .await?
    .ok_or_else(|| laravel::Error::msg("Could not list repository refs."))
}

pub(super) async fn run(path: &Path, args: &[&str], max_bytes: usize) -> laravel::Result<Option<Vec<u8>>> {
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

    // Bound output before reading it into memory. Dropping the child also stops a timed-out command.
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| laravel::Error::msg("Git output is unavailable."))?;
    timeout(GIT_TIMEOUT, async {
        let mut output = Vec::new();
        stdout.take(max_bytes as u64 + 1).read_to_end(&mut output).await?;
        if output.len() > max_bytes {
            return Err(laravel::Error::msg("Git output exceeded the release limit."));
        }
        let status = child.wait().await?;
        Ok(status.success().then_some(output))
    })
    .await
    .map_err(|_| laravel::Error::msg("Git command timed out."))?
}
