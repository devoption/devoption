use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Value, json};

use crate::models::{Idea, IdeaArgument, IdeaTask, Organization, Project, User};
use crate::support::ideas::{self, Scope};

const PAGE_SIZE: usize = 40;

#[laravel::query]
pub struct Filters {
    organization: Option<u64>,
    project: Option<u64>,
    status: Option<String>,
    before: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewIdea {
    #[validate(required, max_length(160))]
    title: String,
    #[validate(max_length(8000))]
    description: Option<String>,
    #[validate(required)]
    kind: String,
    organization_id: Option<u64>,
    project_id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct EditIdea {
    #[validate(required, max_length(160))]
    title: String,
    #[validate(max_length(8000))]
    description: Option<String>,
    #[validate(required)]
    kind: String,
    #[validate(required)]
    status: String,
    #[validate(max_length(2000))]
    decision_note: Option<String>,
    organization_id: Option<u64>,
    project_id: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScopeOption {
    id: u64,
    label: String,
}

fn scope_value(scope: &Scope) -> Value {
    json!({
        "organizationId": scope.organization_id(),
        "projectId": scope.project_id(),
        "label": scope.project.as_ref().zip(scope.organization.as_ref())
            .map(|(project, org)| format!("{}/{}", org.full_path, project.slug))
            .or_else(|| scope.organization.as_ref().map(|org| org.full_path.clone()))
            .unwrap_or_else(|| "Global".into()),
    })
}

fn list_url(scope: &Scope) -> String {
    match (scope.organization_id(), scope.project_id()) {
        (_, Some(id)) => format!("/ideas?project={id}"),
        (Some(id), None) => format!("/ideas?organization={id}"),
        _ => "/ideas".into(),
    }
}

async fn scope_options(orgs: &[Organization]) -> laravel::Result<Value> {
    let ids: Vec<_> = orgs.iter().map(|org| org.id).collect();
    let projects = Project::query()
        .filter(Project::organization_id.is_in(&ids))
        .order_by(Project::slug)
        .get()
        .await?;
    let organizations: Vec<_> = orgs
        .iter()
        .map(|org| ScopeOption {
            id: org.id,
            label: org.full_path.clone(),
        })
        .collect();
    let projects: Vec<_> = projects
        .into_iter()
        .filter_map(|project| {
            let org = orgs.iter().find(|org| org.id == project.organization_id)?;
            Some(ScopeOption {
                id: project.id,
                label: format!("{}/{}", org.full_path, project.slug),
            })
        })
        .collect();
    Ok(json!({ "organizations": organizations, "projects": projects }))
}

pub async fn index(Authenticated(actor): Authenticated<User>, Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let scope = Scope::visible(&actor, filters.organization, filters.project).await?;
    let orgs = ideas::visible_organizations(&actor).await?;
    let ids: Vec<_> = orgs.iter().map(|org| org.id).collect();
    let mut query = Idea::query();
    if let Some(project) = scope.project_id() {
        query = query.filter(Idea::project_id.eq(project));
    } else if let Some(org) = scope.organization_id() {
        query = query.filter(Idea::organization_id.eq(org));
    } else {
        query = query
            .filter((Idea::organization_id.is_null() & Idea::project_id.is_null()) | Idea::organization_id.is_in(&ids));
    }
    let status = filters
        .status
        .as_deref()
        .filter(|status| *status == "all" || ideas::valid_status(status))
        .unwrap_or("active");
    query = match status {
        "active" => query.filter(Idea::status.is_in(["open", "accepted"])),
        "all" => query,
        value => query.filter(Idea::status.eq(value)),
    };
    if let Some(before) = filters.before {
        query = query.filter(Idea::id.lt(before));
    }
    let mut rows = query
        .order_by(Idea::id.desc())
        .limit(PAGE_SIZE as u64 + 1)
        .get()
        .await?;
    let older = if rows.len() > PAGE_SIZE {
        rows.pop();
        rows.last().map(|idea| idea.id)
    } else {
        None
    };

    let project_ids: Vec<_> = rows.iter().filter_map(|idea| idea.project_id).collect();
    let projects = Project::query().filter(Project::id.is_in(&project_ids)).get().await?;
    let entries: Vec<_> = rows
        .into_iter()
        .map(|idea| {
            let org = orgs.iter().find(|org| Some(org.id) == idea.organization_id);
            let label = org
                .map(|org| {
                    projects
                        .iter()
                        .find(|project| Some(project.id) == idea.project_id)
                        .map_or_else(
                            || org.full_path.clone(),
                            |project| format!("{}/{}", org.full_path, project.slug),
                        )
                })
                .unwrap_or_else(|| "Global".into());
            json!({
                "id": idea.id, "title": idea.title, "kind": idea.kind, "status": idea.status,
                "scopeLabel": label, "source": if idea.feedback_key_id.is_some() { "product" } else { "internal" },
                "createdAt": idea.created_at.to_string(),
            })
        })
        .collect();
    let can_manage_feedback = scope.project.is_some() && scope.can_govern(&actor).await?;
    let return_url = scope
        .project
        .as_ref()
        .zip(scope.organization.as_ref())
        .map(|(p, org)| p.url(org))
        .or_else(|| scope.organization.as_ref().map(|org| format!("/{}", org.full_path)));
    Ok(inertia::render(
        "ideas/Index",
        props! {
            ideas => entries, scope => scope_value(&scope), status, older, before => filters.before,
            options => scope_options(&orgs).await?, canManageFeedback => can_manage_feedback, returnUrl => return_url,
        },
    ))
}

pub async fn create(
    Authenticated(actor): Authenticated<User>,
    Query(filters): Query<Filters>,
) -> laravel::Result<Page> {
    let scope = Scope::visible(&actor, filters.organization, filters.project).await?;
    Ok(inertia::render(
        "ideas/Create",
        props! {
            scope => scope_value(&scope), options => scope_options(&ideas::visible_organizations(&actor).await?).await?,
            returnUrl => list_url(&scope),
        },
    ))
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<NewIdea>,
) -> laravel::Result<Redirect> {
    let scope = Scope::visible(&actor, form.organization_id, form.project_id).await?;
    if !ideas::valid_kind(&form.kind) {
        invalid!(kind => "Choose an idea type.");
    }
    let idea = create!(Idea {
        organization_id: scope.organization_id(),
        project_id: scope.project_id(),
        author_id: Some(actor.id),
        title: form.title,
        description: form.description,
        kind: form.kind,
        status: "open",
    })
    .await?;
    Ok(back_to_idea(idea.id))
}

async fn visible_idea(actor: &User, id: u64, lock: bool) -> laravel::Result<(Idea, Scope)> {
    let query = Idea::query().filter(Idea::id.eq(id));
    let idea = if lock {
        query.lock_for_update().first().await?
    } else {
        query.first().await?
    }
    .or_abort(404)?;
    let scope = Scope::visible(actor, idea.organization_id, idea.project_id).await?;
    Ok((idea, scope))
}

pub async fn show(Authenticated(actor): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    let (idea, scope) = visible_idea(&actor, id, false).await?;
    let can_manage = scope.can_manage(&actor, &idea).await?;
    let tasks = IdeaTask::query()
        .filter(IdeaTask::idea_id.eq(id))
        .order_by(IdeaTask::id)
        .get()
        .await?;
    let arguments = IdeaArgument::query()
        .filter(IdeaArgument::idea_id.eq(id))
        .order_by(IdeaArgument::id)
        .get()
        .await?;
    let people: Vec<_> = tasks
        .iter()
        .filter_map(|task| task.assignee_id)
        .chain(arguments.iter().filter_map(|argument| argument.author_id))
        .chain(idea.author_id)
        .chain(idea.owner_id)
        .collect();
    let people = User::query().filter(User::id.is_in(people)).get().await?;
    let name = |id| people.iter().find(|user| Some(user.id) == id).map(User::name);
    let argument_rows: Vec<_> = arguments
        .into_iter()
        .map(|argument| {
            json!({
                "id": argument.id, "side": argument.side, "body": argument.body, "weight": argument.weight,
                "author": name(argument.author_id),
            })
        })
        .collect();
    let task_rows: Vec<_> = tasks
        .into_iter()
        .map(|task| {
            json!({
                "id": task.id, "title": task.title, "status": task.status, "assigneeId": task.assignee_id,
                "assignee": name(task.assignee_id), "canUpdate": can_manage || task.assignee_id == Some(actor.id),
            })
        })
        .collect();
    let entry = json!({
        "id": idea.id, "title": idea.title, "description": idea.description, "kind": idea.kind,
        "status": idea.status, "decisionNote": idea.decision_note, "author": name(idea.author_id), "owner": name(idea.owner_id),
        "source": if idea.feedback_key_id.is_some() { "product" } else { "internal" },
        "createdAt": idea.created_at.to_string(),
    });
    let options = if can_manage {
        Some(scope_options(&ideas::visible_organizations(&actor).await?).await?)
    } else {
        None
    };
    let assignees = if can_manage {
        scope.assignment_choices().await?
    } else {
        Vec::new()
    };
    Ok(inertia::render(
        "ideas/Show",
        props! {
            idea => entry, scope => scope_value(&scope), canManage => can_manage, tasks => task_rows,
            arguments => argument_rows, options, assignees, returnUrl => list_url(&scope),
        },
    ))
}

pub async fn update(
    Authenticated(actor): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<EditIdea>,
) -> laravel::Result<Redirect> {
    laravel::db::transaction(async |_| {
        let (idea, current) = visible_idea(&actor, id, true).await?;
        laravel::abort_unless(current.can_manage(&actor, &idea).await?, 403)?;
        if !ideas::valid_kind(&form.kind) { invalid!(kind => "Choose an idea type."); }
        if !ideas::valid_status(&form.status) { invalid!(status => "Choose a triage status."); }
        let next = Scope::visible(&actor, form.organization_id, form.project_id).await?;
        if current.organization_id() != next.organization_id() || current.project_id() != next.project_id() {
            let narrows = current.organization_id().is_none()
                || (current.organization_id() == next.organization_id() && current.project_id().is_none());
            if !narrows && (!current.can_govern(&actor).await? || !next.can_govern(&actor).await?) {
                invalid!(project_id => "Only scope managers can move an idea out of its current project or organization.");
            }
            for task in IdeaTask::query().filter(IdeaTask::idea_id.eq(id) & IdeaTask::assignee_id.is_not_null()).get().await? {
                if let Some(user) = User::find(task.assignee_id.expect("non-null assignee")).await?
                    && !next.contains_assignee(&user).await?
                {
                    invalid!(project_id => "Unassign tasks whose owners don't have access to the new scope first.");
                }
            }
        }
        let owner_id = if form.status == "accepted" && (idea.status != "accepted" || idea.owner_id.is_none()) {
            Some(actor.id)
        } else {
            idea.owner_id
        };
        update!(Idea::query().filter(Idea::id.eq(id)) {
            organization_id: next.organization_id(), project_id: next.project_id(), title: &form.title,
            description: &form.description, kind: &form.kind, status: &form.status,
            decision_note: &form.decision_note, owner_id,
        }).await?;
        Ok(back_to_idea(id))
    }).await
}

#[laravel::input]
#[validate(authenticated)]
pub struct AddArgument {
    side: String,
    #[validate(required, max_length(2000))]
    body: String,
    #[validate(min_value(1), max_value(5))]
    weight: Option<i32>,
}

pub async fn add_argument(
    Authenticated(actor): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<AddArgument>,
) -> laravel::Result<Redirect> {
    laravel::db::transaction(async |_| {
        visible_idea(&actor, id, true).await?;
        if !matches!(form.side.as_str(), "pro" | "con") {
            invalid!(side => "Choose pro or con.");
        }
        create!(IdeaArgument {
            idea_id: id,
            author_id: Some(actor.id),
            side: &form.side,
            body: &form.body,
            weight: form.weight,
        })
        .await?;
        Ok(back_to_idea(id))
    })
    .await
}

#[laravel::input]
#[validate(authenticated)]
pub struct AddTask {
    #[validate(required, max_length(160))]
    title: String,
    assignee_id: Option<u64>,
}

pub async fn add_task(
    Authenticated(actor): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<AddTask>,
) -> laravel::Result<Redirect> {
    laravel::db::transaction(async |_| {
        let (idea, scope) = visible_idea(&actor, id, true).await?;
        if form.assignee_id.is_some() {
            laravel::abort_unless(scope.can_manage(&actor, &idea).await?, 403)?;
        }
        let assignee_id = scope.assignee(form.assignee_id).await?;
        create!(IdeaTask {
            idea_id: id,
            title: &form.title,
            status: "todo",
            assignee_id
        })
        .await?;
        Ok(back_to_idea(id))
    })
    .await
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateTask {
    status: String,
    assignee_id: Option<u64>,
}

pub async fn update_task(
    Authenticated(actor): Authenticated<User>,
    Params((id, task_id)): Params<(u64, u64)>,
    Valid(form): Valid<UpdateTask>,
) -> laravel::Result<Redirect> {
    laravel::db::transaction(async |_| {
        let (idea, scope) = visible_idea(&actor, id, true).await?;
        let task = IdeaTask::first_where(IdeaTask::id.eq(task_id) & IdeaTask::idea_id.eq(id))
            .await?
            .or_abort(404)?;
        let manage = scope.can_manage(&actor, &idea).await?;
        laravel::abort_unless(manage || task.assignee_id == Some(actor.id), 403)?;
        if !matches!(form.status.as_str(), "todo" | "in_progress" | "done") {
            invalid!(status => "Choose a task status.");
        }
        let assignee = if manage {
            scope.assignee(form.assignee_id).await?
        } else {
            laravel::abort_unless(form.assignee_id.is_none() || form.assignee_id == task.assignee_id, 403)?;
            task.assignee_id
        };
        update!(IdeaTask::query().filter(IdeaTask::id.eq(task.id)) {
            status: &form.status, assignee_id: assignee,
        })
        .await?;
        Ok(back_to_idea(id))
    })
    .await
}

fn back_to_idea(id: u64) -> Redirect {
    Redirect::to(format!("/ideas/{id}"))
}
