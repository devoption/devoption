use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::{SupportImpersonation, User};

pub const SESSION_KEY: &str = "support_impersonation";
// Session guard cookie name in Laravel for Rust 0.1.5. Never persist the target's identity in it.
pub const REMEMBER_COOKIE: &str = "remember_web";
pub const END_PATH: &str = "/impersonation/stop";

#[derive(Serialize, Deserialize)]
pub struct SupportSession {
    pub id: u64,
    fingerprint: [u8; 32],
    #[serde(default)]
    users_query: Option<String>,
    #[serde(default)]
    pub verified_two_factor: Option<(u64, i64)>,
}

impl SupportSession {
    pub fn new(
        id: u64,
        administrator: &User,
        users_query: Option<&str>,
        verified_two_factor: Option<(u64, i64)>,
    ) -> Self {
        Self {
            id,
            verified_two_factor,
            fingerprint: fingerprint(administrator),
            users_query: users_query.filter(|query| !query.is_empty()).map(str::to_owned),
        }
    }

    pub fn users_url(&self) -> String {
        match &self.users_query {
            Some(query) => format!("/admin/users?{query}"),
            None => "/admin/users".to_owned(),
        }
    }

    pub async fn administrator(&self, record: &SupportImpersonation) -> laravel::Result<Option<User>> {
        let Some(user) = User::find(record.administrator_id).await? else {
            return Ok(None);
        };
        if !user.is_admin().await? || fingerprint(&user) != self.fingerprint {
            return Ok(None);
        }
        Ok(Some(user))
    }
}

fn fingerprint(user: &User) -> [u8; 32] {
    Sha256::digest(user.password.as_ref().as_bytes()).into()
}

pub async fn finish(session: &Session, reason: &str) -> laravel::Result<()> {
    if let Some(active) = session.get::<SupportSession>(SESSION_KEY)
        && let Some(record) = SupportImpersonation::find(active.id).await?
    {
        record.end(reason).await?;
    }
    session.invalidate()
}
