use laravel::crypt::Encrypted;
use laravel::model::model;
use laravel::prelude::Enum;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Role, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TwoFactorPolicy {
    Optional,
    Admins,
    Everyone,
}

#[model]
pub struct AuthenticationSetting {
    pub id: u64,
    pub registration_enabled: bool,
    pub two_factor_policy: TwoFactorPolicy,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl AuthenticationSetting {
    pub async fn current() -> laravel::Result<Self> {
        Self::find_or_fail(1).await
    }

    pub async fn requires_two_factor(&self, user: &User) -> laravel::Result<bool> {
        match self.two_factor_policy {
            TwoFactorPolicy::Optional => Ok(false),
            TwoFactorPolicy::Everyone => Ok(true),
            TwoFactorPolicy::Admins => Ok(user.roles().get().await?.iter().any(Role::has_admin_permissions)),
        }
    }
}

#[model]
pub struct AuthenticationProvider {
    pub id: u64,
    pub provider: String,
    pub enabled: bool,
    pub client_id: String,
    #[serde(skip)]
    pub client_secret: Encrypted<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl AuthenticationProvider {
    pub async fn google() -> laravel::Result<Option<Self>> {
        Self::first_where(Self::provider.eq("google")).await
    }
}

#[model]
pub struct ExternalIdentity {
    pub id: u64,
    pub user_id: u64,
    pub provider: String,
    pub subject: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
