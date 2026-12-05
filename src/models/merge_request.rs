use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct MergeRequest {
    pub id: u64,
    pub repository_id: u64,
    pub source_branch: String,
    pub target_branch: String,
    pub title: String,
    pub description: Option<String>,
    #[default]
    pub status: String,
    pub author_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
