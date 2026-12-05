use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Idea {
    pub id: u64,
    pub organization_id: Option<u64>,
    pub project_id: Option<u64>,
    pub author_id: Option<u64>,
    pub owner_id: Option<u64>,
    pub feedback_key_id: Option<u64>,
    pub intake_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub kind: String,
    pub status: String,
    pub decision_note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct IdeaArgument {
    pub id: u64,
    pub idea_id: u64,
    pub author_id: Option<u64>,
    pub side: String,
    pub body: String,
    pub weight: Option<i32>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct IdeaTask {
    pub id: u64,
    pub idea_id: u64,
    pub assignee_id: Option<u64>,
    pub title: String,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
