use std::collections::HashSet;
use std::path::Path;
use std::process::Stdio;

use laravel::str::Uuid;
use serde::Serialize;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::Command,
    time::timeout,
};

use super::{GIT_TIMEOUT, bare_repo_path, is_object_id, is_valid_branch_name, resolve_branch, run_bounded};

const LIST_BYTES: usize = 512 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedBranch {
    name: String,
    sha: String,
    committed_at: String,
    protected: bool,
    merged: bool,
    can_delete: bool,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Branches {
    branches: Vec<ManagedBranch>,
    truncated: bool,
}

pub fn is_protected(name: &str, default_branch: &str) -> bool {
    name == default_branch || name == "main"
}

pub async fn list(storage_key: Uuid, default_branch: &str) -> laravel::Result<Branches> {
    let path = bare_repo_path(storage_key);
    if !path.is_dir() {
        return Ok(Branches::default());
    }
    let head = head_ref(&path).await?;
    let merged = if let Some(target) = resolve_branch(&path, default_branch).await? {
        run_bounded(
            &path,
            &[
                "for-each-ref",
                &format!("--merged={target}"),
                "--format=%(refname:lstrip=2)",
                "refs/heads",
            ],
            LIST_BYTES,
        )
        .await?
        .map(|out| {
            String::from_utf8_lossy(&out.bytes)
                .split_inclusive('\n')
                .filter_map(|line| line.strip_suffix('\n'))
                .map(str::to_owned)
                .collect::<HashSet<_>>()
        })
        .unwrap_or_default()
    } else {
        HashSet::new()
    };
    let Some(output) = run_bounded(
        &path,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname:lstrip=2)%00%(objectname)%00%(committerdate:iso-strict)",
            "refs/heads",
        ],
        LIST_BYTES,
    )
    .await?
    else {
        return Err(laravel::Error::msg("Could not list repository branches."));
    };
    let branches = String::from_utf8_lossy(&output.bytes)
        .split_inclusive('\n')
        .filter_map(|line| {
            let mut fields = line.strip_suffix('\n')?.split('\0');
            let (name, sha, date) = (fields.next()?, fields.next()?, fields.next()?);
            if !is_object_id(sha) {
                return None;
            }
            let protected =
                is_protected(name, default_branch) || head.as_deref() == Some(&format!("refs/heads/{name}"));
            Some(ManagedBranch {
                name: name.to_owned(),
                sha: sha.to_owned(),
                committed_at: date.to_owned(),
                protected,
                merged: merged.contains(name),
                can_delete: head.is_some() && !protected && is_valid_branch_name(name),
            })
        })
        .collect();
    Ok(Branches {
        branches,
        truncated: output.truncated,
    })
}

pub enum Deletion {
    Deleted,
    Protected,
    Stale,
    NotMerged,
    Refused,
}

pub async fn delete(
    storage_key: Uuid,
    default_branch: &str,
    source: &str,
    expected_sha: &str,
    require_merged_into: Option<&str>,
) -> laravel::Result<Deletion> {
    if is_protected(source, default_branch) || !is_valid_branch_name(source) || !is_object_id(expected_sha) {
        return Ok(Deletion::Protected);
    }
    let path = bare_repo_path(storage_key);
    if !path.is_dir() {
        return Ok(Deletion::Stale);
    }
    let Some(head) = head_ref(&path).await? else {
        return Ok(Deletion::Refused);
    };
    let source_ref = format!("refs/heads/{source}");
    if head == source_ref {
        return Ok(Deletion::Protected);
    }
    if resolve_branch(&path, source).await?.as_deref() != Some(expected_sha) {
        return Ok(Deletion::Stale);
    }
    let mut commands = String::from("start\n");
    let mut verifying_head_target = false;
    if let Some(target) = require_merged_into {
        let Some(target_sha) = resolve_branch(&path, target).await? else {
            return Ok(Deletion::NotMerged);
        };
        if source == target
            || run_bounded(&path, &["merge-base", "--is-ancestor", expected_sha, &target_sha], 128)
                .await?
                .is_none()
        {
            return Ok(Deletion::NotMerged);
        }
        let target_ref = format!("refs/heads/{target}");
        // Git already locks HEAD while verifying its referent and rejects a duplicate verification.
        verifying_head_target = target_ref == head;
        commands.push_str(&format!("option no-deref\nverify {target_ref} {target_sha}\n"));
    }
    if !verifying_head_target {
        commands.push_str(&format!("option no-deref\nsymref-verify HEAD {head}\n"));
    }
    commands.push_str(&format!(
        "option no-deref\ndelete {source_ref} {expected_sha}\nprepare\n"
    ));
    let mut child = Command::new("git")
        .args([
            "--no-replace-objects",
            "-c",
            "core.hooksPath=/dev/null",
            "update-ref",
            "--stdin",
        ])
        .current_dir(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut stdin = child.stdin.take().expect("Git transaction stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("Git transaction stdout"));
    timeout(GIT_TIMEOUT, async {
        stdin.write_all(commands.as_bytes()).await?;
        let mut line = String::new();
        for expected in ["start: ok\n", "prepare: ok\n"] {
            if stdout.read_line(&mut line).await? == 0 || line != expected {
                return Ok(Deletion::Refused);
            }
            line.clear();
        }
        if verifying_head_target && head_ref(&path).await?.as_deref() != Some(&head) {
            stdin.write_all(b"abort\n").await?;
            return Ok(Deletion::Refused);
        }
        stdin.write_all(b"commit\n").await?;
        drop(stdin);
        Ok(if child.wait().await?.success() {
            Deletion::Deleted
        } else {
            Deletion::Refused
        })
    })
    .await
    .map_err(|_| laravel::Error::msg("Git branch deletion timed out."))?
}

async fn head_ref(path: &Path) -> laravel::Result<Option<String>> {
    let result = run_bounded(path, &["symbolic-ref", "-q", "HEAD"], 1024).await?;
    Ok(result.and_then(|result| {
        let value = String::from_utf8(result.bytes).ok()?;
        let reference = value.trim_end_matches('\n');
        let name = reference.strip_prefix("refs/heads/")?;
        is_valid_branch_name(name).then(|| reference.to_owned())
    }))
}
