use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tokio::fs;
use tokio::io::AsyncReadExt;

use super::registry;

pub const MAX_LOG_BYTES: u64 = 8 * 1024 * 1024;
const WINDOW_BYTES: usize = 64 * 1024;

const JOBS: &[(&str, &str)] = &[
    ("vulnerabilities", "Vulnerability report"),
    ("sbom", "Software bill of materials"),
    ("rustfmt", "Rust formatting"),
    ("clippy", "Rust lint"),
    ("npm-install", "Frontend dependencies"),
    ("frontend-lint", "Frontend lint"),
    ("frontend-types", "Frontend typecheck"),
    ("frontend-tests", "Frontend tests"),
    ("frontend-build", "Frontend assets"),
    ("rust-tests", "Rust tests"),
    ("doctests", "Rust doctests"),
    ("coverage", "Rust coverage"),
    ("app-bundle", "Native app bundle"),
    ("app-bundle-arm64", "Native app bundle (Linux ARM64)"),
    ("app-bundle-amd64", "Native app bundle (Linux x86-64)"),
    ("cargo-package", "Cargo package"),
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    jobs: Vec<Job>,
    output: Option<Output>,
    capture_limit_reached: bool,
}

#[derive(Serialize)]
struct Job {
    id: &'static str,
    name: &'static str,
    status: &'static str,
    #[serde(skip)]
    start: usize,
    #[serde(skip)]
    end: usize,
}

#[derive(Serialize)]
struct Output {
    job: Option<&'static str>,
    text: String,
    clipped: bool,
}

pub fn live_path(root: &Path, repository_id: u64, run_id: u64) -> PathBuf {
    root.join("live")
        .join(repository_id.to_string())
        .join(format!("{run_id}.log"))
}

pub async fn snapshot(
    root: &Path,
    repository_id: u64,
    run_id: u64,
    status: &str,
    archived_digest: Option<&str>,
    job: Option<&str>,
) -> laravel::Result<Snapshot> {
    let path = match status {
        "queued" => return Ok(parse(&[], status, job)),
        "running" => live_path(root, repository_id, run_id),
        _ => match archived_digest {
            Some(digest) => registry::blob_path(root, digest)?,
            None => live_path(root, repository_id, run_id),
        },
    };
    let mut bytes = Vec::new();
    match fs::symlink_metadata(&path).await {
        Ok(meta) if meta.is_file() => match fs::File::open(&path).await {
            Ok(file) => {
                file.take(MAX_LOG_BYTES).read_to_end(&mut bytes).await?;
            }
            Err(error) if error.kind() == ErrorKind::NotFound => (),
            Err(error) => return Err(error.into()),
        },
        Ok(_) => (),
        Err(error) if error.kind() == ErrorKind::NotFound => (),
        Err(error) => return Err(error.into()),
    }
    Ok(parse(&bytes, status, job))
}

fn parse(log: &[u8], status: &str, selected_job: Option<&str>) -> Snapshot {
    let mut jobs: Vec<Job> = Vec::new();
    let mut offset = 0;
    for line in log.split_inclusive(|&byte| byte == b'\n') {
        let start = offset;
        offset += line.len();
        let Some(line) = line.strip_suffix(b"\n") else {
            continue;
        };
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if let Some(name) = line.strip_prefix(b"--- ").and_then(|line| line.strip_suffix(b" ---"))
            && let Some(&(id, name)) = JOBS.iter().find(|(_, title)| title.as_bytes() == name)
            && !jobs.iter().any(|job| job.id == id)
        {
            if let Some(job) = jobs.last_mut()
                && job.status == "running"
            {
                job.status = "interrupted";
                job.end = start;
            }
            jobs.push(Job {
                id,
                name,
                status: "running",
                start: offset,
                end: log.len(),
            });
        } else if let Some(job) = jobs.last_mut()
            && job.status == "running"
        {
            for (prefix, outcome) in [(b"Passed: ".as_slice(), "passed"), (b"Failed: ".as_slice(), "failed")] {
                if line.strip_prefix(prefix) == Some(job.name.as_bytes()) {
                    job.status = outcome;
                    job.end = start;
                    break;
                }
            }
        }
    }
    if status != "running"
        && let Some(job) = jobs.last_mut()
        && job.status == "running"
    {
        job.status = "interrupted";
    }
    let output = match selected_job {
        Some(id) => jobs
            .iter()
            .find(|job| job.id == id)
            .map(|job| window(Some(job.id), &log[job.start..job.end])),
        None if !log.is_empty() => Some(window(None, log)),
        None => None,
    };
    Snapshot {
        jobs,
        output,
        capture_limit_reached: log.len() as u64 >= MAX_LOG_BYTES,
    }
}

fn window(job: Option<&'static str>, log: &[u8]) -> Output {
    let start = log.len().saturating_sub(WINDOW_BYTES);
    let mut text = String::from_utf8_lossy(&log[start..]).into_owned();
    text.retain(|character| !character.is_control() || character == '\n' || character == '\t');
    Output {
        job,
        text,
        clipped: start > 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_arm64_and_amd64_build_logs_separate() {
        let log = b"--- Native app bundle (Linux ARM64) ---\narm output\nPassed: Native app bundle (Linux ARM64)\n--- Native app bundle (Linux x86-64) ---\nx86 output\nPassed: Native app bundle (Linux x86-64)\n";
        let snapshot = parse(log, "passed", Some("app-bundle-amd64"));
        assert_eq!(
            snapshot.jobs.iter().map(|job| (job.id, job.status)).collect::<Vec<_>>(),
            vec![("app-bundle-arm64", "passed"), ("app-bundle-amd64", "passed")]
        );
        assert_eq!(snapshot.output.unwrap().text, "x86 output\n");
    }

    #[test]
    fn separates_job_output_and_tracks_result_changes() {
        let pending = b"\n--- Rust lint ---\nchecking source\nPassed: Rust lint\n\n--- Rust tests ---\nrun test 1\n";
        let live = parse(pending, "running", Some("rust-tests"));
        assert_eq!(live.jobs[0].status, "passed");
        assert_eq!(live.jobs[1].status, "running");
        assert_eq!(live.output.unwrap().text, "run test 1\n");
        let stopped = parse(pending, "failed", Some("clippy"));
        assert_eq!(stopped.jobs[1].status, "interrupted");
        assert_eq!(stopped.output.unwrap().text, "checking source\n");
        let failed = parse(&[pending.as_slice(), b"Failed: Rust tests\n"].concat(), "failed", None);
        assert_eq!(failed.jobs[1].status, "failed");
        assert!(failed.output.unwrap().text.contains("checking source"));
    }

    #[test]
    fn caps_output_and_keeps_control_characters_out_of_the_viewer() {
        let bytes = [vec![b'a'; WINDOW_BYTES + 4], b"\0\x07tail\n".to_vec()].concat();
        let pane = parse(&bytes, "running", None).output.unwrap();
        assert!(pane.clipped);
        assert!(!pane.text.chars().any(|value| value == '\0' || value == '\x07'));
        assert!(pane.text.ends_with("tail\n"));
    }

    #[tokio::test]
    async fn reads_live_then_archived_output_without_mixing_attempts() -> laravel::Result<()> {
        let root = std::env::temp_dir().join(laravel::str::uuid7().to_string());
        let log = live_path(&root, 19, 21);
        fs::create_dir_all(log.parent().unwrap()).await?;
        fs::write(&log, b"--- Rust formatting ---\nchecking\n").await?;
        let live = snapshot(&root, 19, 21, "running", None, None).await?;
        assert_eq!(live.jobs[0].status, "running");
        assert!(snapshot(&root, 19, 21, "queued", None, None).await?.output.is_none());
        assert!(snapshot(&root, 20, 21, "running", None, None).await?.output.is_none());
        fs::write(&log, b"--- Rust formatting ---\nchecking\nPassed: Rust formatting\n").await?;
        let blob = registry::store(&root, &log, "log", "worker.log").await?;
        fs::remove_file(&log).await?;
        let archived = snapshot(&root, 19, 21, "passed", Some(&blob.digest), Some("rustfmt")).await?;
        assert_eq!(archived.jobs[0].status, "passed");
        assert_eq!(archived.output.unwrap().text, "checking\n");
        fs::remove_dir_all(root).await?;
        Ok(())
    }
}
