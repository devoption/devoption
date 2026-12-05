use laravel::model::{model, update};
use laravel::time::Timestamp;

#[model]
pub struct SupportImpersonation {
    pub id: u64,
    pub administrator_id: u64,
    pub target_id: u64,
    pub expires_at: Timestamp,
    pub ended_at: Option<Timestamp>,
    pub end_reason: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl SupportImpersonation {
    pub async fn end(&self, reason: &str) -> laravel::Result<bool> {
        let active = Self::query().filter(Self::id.eq(self.id) & Self::ended_at.is_null());
        Ok(update!(active {
            ended_at: laravel::now(),
            end_reason: reason
        })
        .await?
            == 1)
    }
}
