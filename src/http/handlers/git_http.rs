use std::io::Read;
use std::process::Stdio;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use flate2::read::GzDecoder;
use laravel::http::{Method, StatusCode};
use laravel::prelude::*;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::models::{PersonalAccessToken, User};
use crate::support::git;
use crate::support::git_auth::{self, GitService};

pub enum GitHttpRoute {
    InfoRefs { repo_path: String },
    Rpc { repo_path: String, service: GitService },
}

/// Detects Git Smart HTTP requests targeting `/{repo_path}.git/info/refs`,
/// `/{repo_path}.git/git-upload-pack`, or `/{repo_path}.git/git-receive-pack`.
pub fn match_git_http(method: &Method, path: &str) -> Option<GitHttpRoute> {
    let trimmed = path.trim_matches('/');

    if (*method == Method::GET || *method == Method::HEAD)
        && let Some(prefix) = trimmed.strip_suffix("/info/refs")
        && let Some(repo_path) = prefix.strip_suffix(".git")
        && !repo_path.is_empty()
    {
        return Some(GitHttpRoute::InfoRefs {
            repo_path: repo_path.to_owned(),
        });
    }

    if *method == Method::POST {
        if let Some(prefix) = trimmed.strip_suffix("/git-upload-pack")
            && let Some(repo_path) = prefix.strip_suffix(".git")
            && !repo_path.is_empty()
        {
            return Some(GitHttpRoute::Rpc {
                repo_path: repo_path.to_owned(),
                service: GitService::UploadPack,
            });
        }

        if let Some(prefix) = trimmed.strip_suffix("/git-receive-pack")
            && let Some(repo_path) = prefix.strip_suffix(".git")
            && !repo_path.is_empty()
        {
            return Some(GitHttpRoute::Rpc {
                repo_path: repo_path.to_owned(),
                service: GitService::ReceivePack,
            });
        }
    }

    None
}

pub async fn handle(route: GitHttpRoute, mut request: Request) -> laravel::Result<Response> {
    match route {
        GitHttpRoute::InfoRefs { repo_path } => handle_info_refs(&repo_path, &request).await,
        GitHttpRoute::Rpc { repo_path, service } => {
            request.load_input().await?;
            handle_rpc(&repo_path, service, &request).await
        }
    }
}

async fn handle_info_refs(repo_path: &str, request: &Request) -> laravel::Result<Response> {
    let service_param = query_param(request.uri().query(), "service");
    let Some(service) = service_param.as_deref().and_then(GitService::from_name) else {
        return Ok(Response::new("Unsupported Git service. Use Smart HTTP.").with_status(StatusCode::FORBIDDEN));
    };

    let Some((user, token)) = authenticate_request(request).await? else {
        return Ok(unauthorized_response());
    };

    let Some(repository) = git_auth::authorize_git_access(&user, repo_path, service, Some(&token)).await? else {
        return Ok(Response::new("Repository not found or access denied.").with_status(StatusCode::FORBIDDEN));
    };

    let bare_path = git::bare_repo_path(repository.storage_key);
    let output = Command::new("git")
        .args([
            service.subcommand(),
            "--stateless-rpc",
            "--advertise-refs",
            bare_path.to_str().unwrap_or_default(),
        ])
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .await
        .map_err(|err| laravel::Error::msg(format!("Failed to run git {}: {err}", service.subcommand())))?;

    if !output.status.success() {
        return Err(laravel::Error::msg(format!(
            "git {} failed: {}",
            service.subcommand(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }

    let announcement = format!("# service={}\n", service.service_name());
    let pkt_header = format!("{:04x}{announcement}0000", announcement.len() + 4);

    let mut body = Vec::with_capacity(pkt_header.len() + output.stdout.len());
    body.extend_from_slice(pkt_header.as_bytes());
    body.extend_from_slice(&output.stdout);

    Ok(Response::new(body)
        .with_status(StatusCode::OK)
        .with_header(
            "content-type",
            format!("application/x-{}-advertisement", service.service_name()),
        )
        .with_header("cache-control", "no-cache"))
}

async fn handle_rpc(repo_path: &str, service: GitService, request: &Request) -> laravel::Result<Response> {
    let Some((user, token)) = authenticate_request(request).await? else {
        return Ok(unauthorized_response());
    };

    let Some(repository) = git_auth::authorize_git_access(&user, repo_path, service, Some(&token)).await? else {
        return Ok(Response::new("Repository not found or access denied.").with_status(StatusCode::FORBIDDEN));
    };

    let raw_bytes = request.content().map(|bytes| bytes.as_ref()).unwrap_or(&[]);
    let payload: Vec<u8> = if request
        .header("content-encoding")
        .is_some_and(|enc| enc.eq_ignore_ascii_case("gzip"))
    {
        let mut decoder = GzDecoder::new(raw_bytes);
        let mut decoded = Vec::new();
        decoder
            .read_to_end(&mut decoded)
            .map_err(|err| laravel::Error::msg(format!("Failed to decode gzip Git payload: {err}")))?;
        decoded
    } else {
        raw_bytes.to_vec()
    };

    let bare_path = git::bare_repo_path(repository.storage_key);
    let mut child = Command::new("git")
        .args([
            service.subcommand(),
            "--stateless-rpc",
            bare_path.to_str().unwrap_or_default(),
        ])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| laravel::Error::msg(format!("Failed to spawn git {}: {err}", service.subcommand())))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(&payload)
            .await
            .map_err(|err| laravel::Error::msg(format!("Failed to write Git RPC input: {err}")))?;
        let _ = stdin.shutdown().await;
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|err| laravel::Error::msg(format!("Failed waiting for git {}: {err}", service.subcommand())))?;

    if !output.status.success() {
        return Err(laravel::Error::msg(format!(
            "git {} failed: {}",
            service.subcommand(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }

    Ok(Response::new(output.stdout)
        .with_status(StatusCode::OK)
        .with_header(
            "content-type",
            format!("application/x-{}-result", service.service_name()),
        )
        .with_header("cache-control", "no-cache"))
}

async fn authenticate_request(request: &Request) -> laravel::Result<Option<(User, PersonalAccessToken)>> {
    if let Some(bearer) = request.bearer_token() {
        return PersonalAccessToken::authenticate(bearer).await;
    }

    let Some(auth_header) = request.header("authorization") else {
        return Ok(None);
    };

    let Some(encoded) = auth_header
        .strip_prefix("Basic ")
        .or_else(|| auth_header.strip_prefix("basic "))
    else {
        return Ok(None);
    };

    let Ok(decoded_bytes) = BASE64.decode(encoded.trim()) else {
        return Ok(None);
    };
    let Ok(decoded) = String::from_utf8(decoded_bytes) else {
        return Ok(None);
    };

    let (username, password) = decoded.split_once(':').unwrap_or((decoded.as_str(), ""));
    let candidate = if !password.is_empty() { password } else { username };

    PersonalAccessToken::authenticate(candidate).await
}

fn unauthorized_response() -> Response {
    Response::new("Authentication required. Use a DevOption personal access token as your password.")
        .with_status(StatusCode::UNAUTHORIZED)
        .with_header("www-authenticate", "Basic realm=\"DevOption Git\"")
}

fn query_param(query: Option<&str>, key: &str) -> Option<String> {
    let query = query?;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            return Some(v.to_owned());
        }
    }
    None
}
