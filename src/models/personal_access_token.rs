use laravel::db::Json;
use laravel::model::{BelongsTo, create, model, update};
use laravel::str;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TokenScope {
    #[serde(rename = "git.read")]
    GitRead,
    #[serde(rename = "git.write")]
    GitWrite,
    #[serde(rename = "cargo.read")]
    CargoRead,
}

impl TokenScope {
    pub const fn label(self) -> &'static str {
        match self {
            Self::GitRead => "Read repositories",
            Self::GitWrite => "Write repositories",
            Self::CargoRead => "Read Cargo packages",
        }
    }
}

#[model]
pub struct PersonalAccessToken {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    pub token_prefix: String,
    #[serde(skip)]
    pub token_hash: String,
    pub scopes: Json<Vec<TokenScope>>,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl PersonalAccessToken {
    pub const PREFIX: &'static str = "dop_";

    pub fn hash_plaintext(plaintext: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(plaintext.as_bytes());
        hex::encode(hasher.finalize())
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires_at| expires_at <= laravel::now().timestamp())
    }

    pub fn can_read_git(&self) -> bool {
        self.scopes.contains(&TokenScope::GitRead) || self.scopes.contains(&TokenScope::GitWrite)
    }

    pub fn can_write_git(&self) -> bool {
        self.scopes.contains(&TokenScope::GitWrite)
    }

    pub async fn issue(
        user: &User,
        name: &str,
        scopes: Vec<TokenScope>,
        expires_at: Option<Timestamp>,
    ) -> laravel::Result<(Self, String)> {
        let plaintext = format!("{}{}", Self::PREFIX, str::random(40));
        let token_prefix: String = plaintext.chars().take(12).collect();
        let token_hash = Self::hash_plaintext(&plaintext);

        let token = create!(Self {
            user_id: user.id,
            name: name.trim(),
            token_prefix,
            token_hash,
            scopes: Json(scopes),
            expires_at,
        })
        .await?;

        Ok((token, plaintext))
    }

    pub async fn authenticate(plaintext: &str) -> laravel::Result<Option<(User, Self)>> {
        let trimmed = plaintext.trim();
        if !trimmed.starts_with(Self::PREFIX) {
            return Ok(None);
        }

        let hash = Self::hash_plaintext(trimmed);
        let Some(mut token) = Self::first_where(Self::token_hash.eq(hash.as_str())).await? else {
            return Ok(None);
        };

        if token.is_expired() {
            return Ok(None);
        }

        let Some(user) = User::find(token.user_id).await? else {
            return Ok(None);
        };

        if !user.has_access().await? {
            return Ok(None);
        }

        let _ = update!(token {
            last_used_at: laravel::now(),
        })
        .await;

        Ok(Some((user, token)))
    }
}
