use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

pub const INVITATION_MINUTES: i64 = 15;
pub const CREDENTIAL_DAYS: i64 = 30;
const ONLINE_WINDOW_SECONDS: i64 = 180;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ClusterScope {
    Shared,
    Organization,
    Project,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum NodeArchitecture {
    X86_64,
    Aarch64,
}

#[model]
pub struct Cluster {
    pub id: u64,
    pub name: String,
    pub scope: ClusterScope,
    pub organization_id: Option<u64>,
    pub project_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ClusterGrant {
    pub id: u64,
    pub cluster_id: u64,
    pub organization_id: Option<u64>,
    pub project_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ClusterNode {
    pub id: u64,
    pub cluster_id: u64,
    pub name: String,
    pub architecture: NodeArchitecture,
    #[serde(skip)]
    pub invitation_hash: Option<String>,
    pub invitation_expires_at: Option<Timestamp>,
    #[serde(skip)]
    pub credential_hash: Option<String>,
    pub credential_expires_at: Option<Timestamp>,
    pub last_seen_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ClusterNode {
    pub fn status(&self, now: Timestamp) -> &'static str {
        if self.revoked_at.is_some() {
            if self.invitation_expires_at.is_some_and(|expires| expires > now) {
                return "invited";
            }
            return "revoked";
        }
        if self.credential_expires_at.is_some_and(|expires| expires <= now) {
            return "expired";
        }
        if self
            .last_seen_at
            .is_some_and(|seen| now.as_second() - seen.as_second() < ONLINE_WINDOW_SECONDS)
        {
            return "connected";
        }
        if self.last_seen_at.is_some() {
            return "offline";
        }
        if self.invitation_expires_at.is_some_and(|expires| expires > now) {
            return "invited";
        }
        "not_enrolled"
    }
}

#[model]
pub struct InfrastructureEvent {
    pub id: u64,
    pub cluster_id: u64,
    pub node_id: Option<u64>,
    pub actor_id: Option<u64>,
    pub event: String,
    pub detail: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
