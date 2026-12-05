use laravel::prelude::*;

use crate::models::{PersonalAccessToken, Repository, RepositoryPolicy, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitService {
    UploadPack,
    ReceivePack,
}

impl GitService {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim() {
            "git-upload-pack" | "git upload-pack" => Some(Self::UploadPack),
            "git-receive-pack" | "git receive-pack" => Some(Self::ReceivePack),
            _ => None,
        }
    }

    pub const fn service_name(self) -> &'static str {
        match self {
            Self::UploadPack => "git-upload-pack",
            Self::ReceivePack => "git-receive-pack",
        }
    }

    pub const fn subcommand(self) -> &'static str {
        match self {
            Self::UploadPack => "upload-pack",
            Self::ReceivePack => "receive-pack",
        }
    }

    pub const fn is_write(self) -> bool {
        matches!(self, Self::ReceivePack)
    }
}

/// Parses an SSH exec command such as `git-upload-pack '/devoption/devoption.io.git'`
/// or `git-receive-pack 'devoption/devoption.io.git'` into `(GitService, clean_repo_full_path)`.
pub fn parse_ssh_git_command(raw: &str) -> Option<(GitService, String)> {
    let trimmed = raw.trim();
    let (cmd, rest) = if let Some(rest) = trimmed.strip_prefix("git-upload-pack ") {
        (GitService::UploadPack, rest)
    } else if let Some(rest) = trimmed.strip_prefix("git-receive-pack ") {
        (GitService::ReceivePack, rest)
    } else if let Some(rest) = trimmed.strip_prefix("git upload-pack ") {
        (GitService::UploadPack, rest)
    } else {
        let rest = trimmed.strip_prefix("git receive-pack ")?;
        (GitService::ReceivePack, rest)
    };

    let arg = rest.trim();
    let unquoted = arg
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .or_else(|| arg.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
        .unwrap_or(arg);

    // Reject shell metacharacters or whitespace in repository paths.
    if unquoted.is_empty()
        || unquoted
            .chars()
            .any(|ch| ch.is_whitespace() || matches!(ch, ';' | '&' | '|' | '$' | '`' | '\\' | '\0'))
    {
        return None;
    }

    let clean = normalize_repo_path(unquoted);
    if clean.is_empty() || clean.contains("..") {
        return None;
    }

    Some((cmd, clean))
}

pub fn normalize_repo_path(path: &str) -> String {
    let trimmed = path.trim().trim_matches('/');
    trimmed.strip_suffix(".git").unwrap_or(trimmed).to_owned()
}

pub async fn authorize_git_access(
    user: &User,
    repo_path: &str,
    service: GitService,
    token: Option<&PersonalAccessToken>,
) -> laravel::Result<Option<Repository>> {
    if !user.has_access().await? {
        return Ok(None);
    }

    if let Some(token) = token {
        let scope_ok = if service.is_write() {
            token.can_write_git()
        } else {
            token.can_read_git()
        };
        if !scope_ok {
            return Ok(None);
        }
    }

    let clean_path = normalize_repo_path(repo_path);
    let Some(repository) = Repository::find_by_full_path(&clean_path).await? else {
        return Ok(None);
    };

    let allowed = if service.is_write() {
        user.can(RepositoryPolicy::push, &repository).await?
    } else {
        user.can(RepositoryPolicy::view, &repository).await?
    };
    if !allowed {
        return Ok(None);
    }

    Ok(Some(repository))
}
