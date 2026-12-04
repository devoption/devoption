use laravel::db;
use laravel::model::model;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, db::Json)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseDocumentation {
    pub source_path: String,
    pub files: Vec<ReleaseDocument>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReleaseDocument {
    pub path: String,
    pub content: String,
}

#[model]
pub struct RepositoryRelease {
    pub id: u64,
    pub repository_id: u64,
    pub tag_name: String,
    pub tag_object_sha: String,
    pub commit_sha: String,
    pub title: String,
    pub notes: Option<String>,
    pub documentation: Option<ReleaseDocumentation>,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
