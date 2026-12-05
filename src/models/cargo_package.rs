use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct CargoPackage {
    pub id: u64,
    pub organization_id: u64,
    pub repository_id: Option<u64>,
    pub name: String,
    pub name_key: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct CargoVersion {
    pub id: u64,
    pub cargo_package_id: u64,
    pub release_id: Option<u64>,
    pub artifact_id: Option<u64>,
    pub version: String,
    pub index_entry: Json<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
