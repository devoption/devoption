use laravel::cache;
use laravel::prelude::*;
use laravel::str;
use serde::{Deserialize, Serialize};
use totp_rs::{Builder, Secret, Totp};

pub const CHALLENGE_SESSION_KEY: &str = "two_factor.challenge";
pub const VERIFIED_SESSION_KEY: &str = "two_factor.verified";

pub fn mark_verified(session: &Session, user_id: u64, confirmed_at: laravel::time::Timestamp) {
    session.put(VERIFIED_SESSION_KEY, (user_id, confirmed_at.as_second()));
}

pub const RECOVERY_CODES_FLASH_KEY: &str = "two_factor_recovery_codes";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingChallenge {
    pub user_id: u64,
    pub remember: bool,
    pub expires_at: i64,
}

pub fn generate_secret() -> String {
    Secret::generate().to_base32()
}

pub fn generate_recovery_codes() -> Vec<String> {
    (0..8)
        .map(|_| format!("{}-{}", str::random(5).to_lowercase(), str::random(5).to_lowercase()))
        .collect()
}

pub fn build_totp(email: &str, secret: &str) -> laravel::Result<Totp> {
    let parsed = Secret::try_from_base32(secret).map_err(|_| laravel::Error::msg("Invalid two-factor secret."))?;
    let issuer = laravel::config().app.name.clone();

    Builder::new()
        .with_secret(parsed)
        .with_account_name(email)
        .with_issuer(Some(issuer))
        .build()
        .map_err(|error| laravel::Error::msg(error.to_string()))
}

pub fn qr_code_data_uri(email: &str, secret: &str) -> laravel::Result<String> {
    let totp = build_totp(email, secret)?;
    let encoded = totp
        .to_qr_base64()
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(format!("data:image/png;base64,{encoded}"))
}

pub async fn verify_and_consume_code(user_id: u64, email: &str, secret: &str, input: &str) -> laravel::Result<bool> {
    let normalized: String = input.chars().filter(|ch| ch.is_ascii_digit()).collect();
    if normalized.len() != 6 {
        return Ok(false);
    }

    let totp = build_totp(email, secret)?;
    let now = laravel::now().timestamp().as_second().max(0) as u64;

    let Some(step) = totp.check(&normalized, now) else {
        return Ok(false);
    };

    // Prevent replaying the same TOTP window within its valid skew period (RFC 6238 §5.2)...
    let replay_key = format!("two_factor:used:{user_id}:{step}");
    cache::add(&replay_key, true, 90.seconds()).await
}

pub fn consume_recovery_code(codes: &[String], input: &str) -> Option<Vec<String>> {
    let normalized = input.trim().to_lowercase();
    if normalized.is_empty() {
        return None;
    }

    let mut matched_index = None;
    for (index, code) in codes.iter().enumerate() {
        if constant_time_bytes_eq(code.as_bytes(), normalized.as_bytes()) {
            matched_index = Some(index);
        }
    }

    let index = matched_index?;
    let mut remaining = codes.to_vec();
    remaining.remove(index);

    Some(remaining)
}

fn constant_time_bytes_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }

    let mut diff = 0u8;
    for (&a, &b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }

    diff == 0
}
