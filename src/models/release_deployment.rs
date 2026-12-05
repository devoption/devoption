use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct ReleaseDeployment {
    pub id: u64,
    pub repository_id: u64,
    pub release_id: u64,
    pub run_id: u64,
    pub cluster_id: u64,
    pub node_id: u64,
    pub requested_by: Option<u64>,
    pub digest: String,
    pub status: String,
    pub diagnostic: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub const PENDING_DEPLOYMENT_STATES: [&str; 2] = ["queued", "running"];

#[model]
pub struct DeploymentWorker {
    pub id: u64,
    pub node_id: u64,
    pub last_poll_at: Timestamp,
}

#[model]
pub struct NodeObservation {
    pub id: u64,
    pub node_id: u64,
    pub cpu_count: i32,
    pub load_millis: i32,
    pub memory_used: i64,
    pub memory_total: i64,
    pub disk_used: i64,
    pub disk_total: i64,
    pub sampled_at: Timestamp,
}

#[model]
pub struct DeploymentObservation {
    pub id: u64,
    pub deployment_id: u64,
    pub endpoint: Option<String>,
    pub healthy: bool,
    pub logs: Option<String>,
    pub sampled_at: Timestamp,
}
