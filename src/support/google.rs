use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use laravel::http::client;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

use crate::models::AuthenticationProvider;

pub const PENDING: &str = "google_auth.pending";
pub const CALLBACK: &str = "/login/google/callback";
const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const USERINFO: &str = "https://openidconnect.googleapis.com/v1/userinfo";

#[derive(Deserialize, Serialize)]
pub struct GoogleAttempt {
    pub state: String,
    verifier: String,
    revision: String,
    pub link_user_id: Option<u64>,
    pub expires_at: i64,
}

impl GoogleAttempt {
    pub fn new(provider: &AuthenticationProvider, link_user_id: Option<u64>) -> Self {
        Self {
            state: laravel::str::random(48),
            verifier: laravel::str::random(64),
            revision: revision(provider),
            link_user_id,
            expires_at: laravel::now().timestamp().as_second() + 600,
        }
    }

    pub fn applies_to(&self, provider: &AuthenticationProvider) -> bool {
        provider.enabled && self.revision == revision(provider)
    }

    pub fn authorization_url(&self, provider: &AuthenticationProvider) -> String {
        let mut url = Url::parse(AUTHORIZE).expect("fixed Google authorization URL");
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier.as_bytes()));
        url.query_pairs_mut().extend_pairs([
            ("client_id", provider.client_id.as_str()),
            ("redirect_uri", callback_url().as_str()),
            ("response_type", "code"),
            ("scope", "openid email"),
            ("state", self.state.as_str()),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("prompt", "select_account"),
        ]);
        url.into()
    }
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
}

#[derive(Deserialize)]
pub struct GoogleIdentity {
    pub sub: String,
    pub email: Option<String>,
    pub email_verified: Option<bool>,
}

pub async fn identity(
    provider: &AuthenticationProvider,
    attempt: &GoogleAttempt,
    code: &str,
) -> Result<GoogleIdentity, client::Error> {
    let token: Token = client::post(TOKEN)
        .timeout(10.seconds())
        .form([
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", callback_url().as_str()),
            ("client_id", provider.client_id.as_str()),
            ("client_secret", provider.client_secret.as_str()),
            ("code_verifier", attempt.verifier.as_str()),
        ])
        .await?
        .ensure_successful()?
        .json()?;

    client::get(USERINFO)
        .timeout(10.seconds())
        .token(&token.access_token)
        .await?
        .ensure_successful()?
        .json()
}

pub fn callback_url() -> String {
    format!("{}{CALLBACK}", laravel::config().app.url.trim_end_matches('/'))
}

fn revision(provider: &AuthenticationProvider) -> String {
    let mut hash = Sha256::new();
    hash.update(provider.client_id.as_bytes());
    hash.update([0]);
    hash.update(provider.client_secret.as_bytes());
    hex::encode(hash.finalize())
}
