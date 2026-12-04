use laravel::model::{BelongsTo, model, update};
use laravel::time::Timestamp;
use russh::keys::{HashAlg, PublicKey};

use crate::models::User;

#[derive(Debug, Clone)]
pub struct ParsedSshKey {
    pub algorithm: String,
    pub public_key: String,
    pub fingerprint: String,
}

#[model]
pub struct SshKey {
    pub id: u64,
    pub user_id: u64,
    pub title: String,
    pub algorithm: String,
    pub public_key: String,
    pub fingerprint: String,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl SshKey {
    pub fn parse_openssh(raw: &str) -> Result<ParsedSshKey, &'static str> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.contains('\n') || trimmed.contains('\r') {
            return Err("Paste a single-line OpenSSH public key (e.g. ssh-ed25519 AAAA...).");
        }

        let parsed = PublicKey::from_openssh(trimmed).map_err(
            |_| "Invalid OpenSSH public key format. Supported types include ssh-ed25519, ssh-rsa, and ecdsa-sha2-*.",
        )?;

        let algorithm = parsed.algorithm().as_str().to_owned();
        let fingerprint = parsed.fingerprint(HashAlg::Sha256).to_string();

        // Store canonical "<algorithm> <base64>" without arbitrary comments or key options.
        let canonical = parsed
            .to_openssh()
            .map_err(|_| "Unable to serialize OpenSSH public key.")?;
        let mut parts = canonical.split_whitespace();
        let algo_part = parts.next().ok_or("Missing SSH key algorithm.")?;
        let data_part = parts.next().ok_or("Missing SSH key data.")?;
        let public_key = format!("{algo_part} {data_part}");

        Ok(ParsedSshKey {
            algorithm,
            public_key,
            fingerprint,
        })
    }

    pub async fn find_by_fingerprint(fingerprint: &str) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::fingerprint.eq(fingerprint)).await
    }

    pub async fn authenticate_fingerprint(fingerprint: &str) -> laravel::Result<Option<(User, Self)>> {
        let Some(mut key) = Self::find_by_fingerprint(fingerprint).await? else {
            return Ok(None);
        };

        let Some(user) = User::find(key.user_id).await? else {
            return Ok(None);
        };

        if !user.has_access().await? {
            return Ok(None);
        }

        let _ = update!(key {
            last_used_at: laravel::now(),
        })
        .await;

        Ok(Some((user, key)))
    }
}
