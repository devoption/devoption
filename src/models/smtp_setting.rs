use laravel::crypt::Encrypted;
use laravel::model::model;
use laravel::prelude::Enum;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SmtpEncryption {
    StartTls,
    Tls,
}

#[model]
pub struct SmtpSetting {
    pub id: u64,
    pub enabled: bool,
    pub host: String,
    pub port: i32,
    pub encryption: SmtpEncryption,
    pub username: String,
    #[serde(skip)]
    pub smtp_password: Encrypted<String>,
    pub sender_email: String,
    pub sender_name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl SmtpSetting {
    pub async fn saved() -> laravel::Result<Option<Self>> {
        Self::find(1).await
    }

    pub async fn active() -> laravel::Result<Option<Self>> {
        Self::first_where(Self::id.eq(1) & Self::enabled.eq(true)).await
    }
}
