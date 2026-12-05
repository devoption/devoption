use std::collections::BTreeMap;

use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Idea, Organization, OrganizationPolicy, Project, User};

#[derive(Default)]
pub struct Scope {
    pub organization: Option<Organization>,
    pub project: Option<Project>,
}

impl Scope {
    pub async fn visible(actor: &User, organization_id: Option<u64>, project_id: Option<u64>) -> laravel::Result<Self> {
        let project = match project_id {
            Some(id) => Some(Project::find(id).await?.or_abort(404)?),
            None => None,
        };
        let project_org = project.as_ref().map(|project| project.organization_id);
        if project_org.is_some() && organization_id.is_some() && project_org != organization_id {
            invalid!(project_id => "That project does not belong to the selected organization.");
        }
        let organization = match project_org.or(organization_id) {
            Some(id) => {
                let organization = Organization::find(id).await?.or_abort(404)?;
                actor.authorize(OrganizationPolicy::view, &organization).await?;
                Some(organization)
            }
            None => None,
        };
        Ok(Self { organization, project })
    }

    pub fn organization_id(&self) -> Option<u64> {
        self.organization.as_ref().map(|org| org.id)
    }

    pub fn project_id(&self) -> Option<u64> {
        self.project.as_ref().map(|project| project.id)
    }

    pub async fn can_manage(&self, actor: &User, idea: &Idea) -> laravel::Result<bool> {
        if idea.author_id == Some(actor.id) || idea.owner_id == Some(actor.id) {
            return Ok(true);
        }
        self.can_govern(actor).await
    }

    pub async fn can_govern(&self, actor: &User) -> laravel::Result<bool> {
        match &self.organization {
            Some(org) => actor.can(OrganizationPolicy::update, org).await,
            None => actor.is_admin().await,
        }
    }

    pub async fn contains_assignee(&self, user: &User) -> laravel::Result<bool> {
        if !user.has_access().await? {
            return Ok(false);
        }
        match &self.organization {
            Some(org) => Ok(org.effective_role_for(user).await?.is_some()),
            None => Ok(true),
        }
    }

    pub async fn assignee(&self, id: Option<u64>) -> laravel::Result<Option<u64>> {
        let Some(id) = id else {
            return Ok(None);
        };
        if let Some(user) = User::find(id).await?
            && self.contains_assignee(&user).await?
        {
            return Ok(Some(id));
        }
        invalid!(assignee_id => "Choose an active user with access to the idea's scope.")
    }

    pub async fn assignment_choices(&self) -> laravel::Result<Vec<serde_json::Value>> {
        let users = if let Some(org) = &self.organization {
            let mut ids: Vec<u64> = org.ancestors().await?.into_iter().map(|ancestor| ancestor.id).collect();
            ids.push(org.id);
            laravel::db::query!(
                "SELECT u.id, u.first_name, u.last_name FROM users u WHERE u.approved_at IS NOT NULL
                 AND EXISTS (SELECT 1 FROM organization_user m WHERE m.user_id = u.id AND m.organization_id IN ({...ids}))
                 AND EXISTS (SELECT 1 FROM role_user r WHERE r.user_id = u.id)
                 ORDER BY u.first_name, u.last_name, u.id"
            ).select_as::<Assignee>().await?
        } else {
            laravel::db::query!(
                "SELECT u.id, u.first_name, u.last_name FROM users u WHERE u.approved_at IS NOT NULL
                 AND EXISTS (SELECT 1 FROM role_user r WHERE r.user_id = u.id)
                 ORDER BY u.first_name, u.last_name, u.id"
            )
            .select_as::<Assignee>()
            .await?
        };
        Ok(users
            .into_iter()
            .map(|user| {
                serde_json::json!({
                    "id": user.id, "name": format!("{} {}", user.first_name, user.last_name).trim(),
                })
            })
            .collect())
    }
}

#[derive(laravel::db::FromRow)]
struct Assignee {
    id: u64,
    first_name: String,
    last_name: String,
}

pub async fn visible_organizations(actor: &User) -> laravel::Result<Vec<Organization>> {
    if actor.is_admin().await? {
        return Organization::query().order_by(Organization::full_path).get().await;
    }
    let mut visible = BTreeMap::new();
    for org in actor.organizations().query().get().await? {
        let prefix = format!("{}/", org.full_path);
        visible.insert(org.full_path.clone(), org);
        for child in Organization::query()
            .filter(Organization::full_path.starts_with(prefix))
            .get()
            .await?
        {
            visible.insert(child.full_path.clone(), child);
        }
    }
    Ok(visible.into_values().collect())
}

pub fn valid_kind(value: &str) -> bool {
    matches!(value, "idea" | "feature" | "bug" | "feedback")
}

pub fn valid_status(value: &str) -> bool {
    matches!(value, "open" | "accepted" | "deferred" | "declined" | "done")
}
