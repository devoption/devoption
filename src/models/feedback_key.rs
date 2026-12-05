use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct FeedbackKey {
    pub id: u64,
    pub project_id: u64,
    pub created_by: Option<u64>,
    pub name: String,
    pub prefix: String,
    #[serde(skip)]
    pub secret_hash: String,
    pub expires_at: Timestamp,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
