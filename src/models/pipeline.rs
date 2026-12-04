use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct PipelineTemplate {
    pub id: u64,
    pub kind: String,
    pub image: String,
    pub enabled: bool,
    pub timeout_seconds: i32,
    pub revision: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct PipelineRun {
    pub id: u64,
    pub repository_id: u64,
    pub branch: String,
    pub commit_sha: String,
    pub tree_sha: String,
    pub kind: String,
    pub image: String,
    pub timeout_seconds: i32,
    pub template_revision: i64,
    pub status: String,
    pub message: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct PipelineArtifact {
    pub id: u64,
    pub run_id: u64,
    pub role: String,
    pub filename: String,
    pub digest: String,
    pub byte_count: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct PipelineReleaseCursor {
    pub id: u64,
    pub repository_id: u64,
    pub commit_sha: String,
    pub blocked_reason: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct PipelinePromotion {
    pub id: u64,
    pub repository_id: u64,
    pub run_id: u64,
    pub release_id: Option<u64>,
    pub commit_sha: String,
    pub tag_name: String,
    pub notes: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
