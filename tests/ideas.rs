use app::models::{FeedbackKey, Idea, IdeaTask, Organization, Project, User};
use laravel::testing::prelude::*;
use sha2::{Digest, Sha256};

#[laravel::test]
async fn ideas_are_scoped_triaged_and_assigned_and_product_feedback_is_create_only(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().member().create().await?;
    let member = User::factory().member().create().await?;
    let outsider = User::factory().member().create().await?;
    for (name, actor) in [("Idea Team", &owner), ("Outside Team", &outsider)] {
        app.post("/organizations")
            .acting_as(&admin)
            .json(json!({ "name": name, "owner_id": actor.id }))
            .await
            .assert_redirect();
    }
    let org = Organization::find_by_full_path("idea-team").await?.unwrap();
    let other_org = Organization::find_by_full_path("outside-team").await?.unwrap();
    app.post("/idea-team/-/members")
        .acting_as(&owner)
        .form([("email", member.email.as_str()), ("role", "member")])
        .await
        .assert_redirect();
    for (space, actor) in [("idea-team", &owner), ("outside-team", &outsider)] {
        app.post(format!("/{space}/-/projects"))
            .acting_as(actor)
            .json(json!({"name": "Product", "slug": "product"}))
            .await
            .assert_redirect();
    }
    let project = Project::find_in_organization(&org, "product").await?.unwrap();
    let other_project = Project::find_in_organization(&other_org, "product").await?.unwrap();

    app.get("/ideas").await.assert_redirect_to("/login");
    app.post("/ideas")
        .acting_as(&member)
        .json(json!({
            "title":"Search improvements", "description":"Support exact matches", "kind":"feature"
        }))
        .await
        .assert_redirect();
    let idea = Idea::first_where(Idea::title.eq("Search improvements")).await?.unwrap();
    let url = format!("/ideas/{}", idea.id);
    app.get("/ideas")
        .acting_as(&outsider)
        .await
        .assert_ok()
        .assert_inertia()
        .component("ideas/Index")
        .equals("ideas.0.title", "Search improvements");

    let edit = |project_id: Option<u64>, status: &str| {
        json!({
            "title":"Search improvements", "description":"Support exact matches", "kind":"feature",
            "status":status, "decision_note":"Clear use case", "project_id":project_id,
        })
    };
    app.put(&url)
        .acting_as(&member)
        .json(edit(Some(project.id), "accepted"))
        .await
        .assert_redirect_to(&url);
    app.get(&url)
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("ideas/Show")
        .equals("idea.owner", member.name())
        .equals("idea.status", "accepted")
        .equals("scope.projectId", project.id);
    app.get(format!("/ideas?organization={}", org.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("ideas.0.title", "Search improvements");
    app.get("/ideas")
        .acting_as(&outsider)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("ideas", json!([]));
    app.get(&url).acting_as(&outsider).await.assert_not_found();
    app.get(format!("/ideas?project={}", project.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.put(&url)
        .acting_as(&member)
        .json(edit(None, "deferred"))
        .await
        .assert_unprocessable()
        .assert_invalid(&["project_id"]);

    app.post(format!("{url}/arguments"))
        .acting_as(&owner)
        .json(json!({
            "side":"pro", "body":"Helps frequent users", "weight":4
        }))
        .await
        .assert_redirect_to(&url);
    app.post(format!("{url}/arguments"))
        .acting_as(&member)
        .json(json!({
            "side":"con", "body":"Needs more testing"
        }))
        .await
        .assert_redirect_to(&url);
    app.post(format!("{url}/arguments"))
        .acting_as(&member)
        .json(json!({
            "side":"con", "body":"Out of range", "weight":6
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["weight"]);

    app.post(format!("{url}/tasks"))
        .acting_as(&owner)
        .json(json!({
            "title":"Prototype matching", "assignee_id":outsider.id,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["assignee_id"]);
    app.post(format!("{url}/tasks"))
        .acting_as(&owner)
        .json(json!({
            "title":"Prototype matching", "assignee_id":member.id,
        }))
        .await
        .assert_redirect_to(&url);
    let task = IdeaTask::first_where(IdeaTask::idea_id.eq(idea.id)).await?.unwrap();
    app.patch(format!("{url}/tasks/{}", task.id))
        .acting_as(&member)
        .json(json!({
            "status":"done", "assignee_id":member.id,
        }))
        .await
        .assert_redirect_to(&url);
    app.get(&url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("arguments.0.weight", 4)
        .equals("arguments.1.side", "con")
        .equals("tasks.0.status", "done")
        .equals("tasks.0.assigneeId", member.id);
    app.put(&url)
        .acting_as(&owner)
        .json(edit(Some(project.id), "deferred"))
        .await
        .assert_redirect_to(&url);
    app.get(format!("/ideas?project={}", project.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("ideas", json!([]));
    app.get(format!("/ideas?project={}&status=deferred", project.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("ideas.0.status", "deferred");

    let keys = format!("/ideas/feedback-keys/{}", project.id);
    app.get(&keys).acting_as(&member).await.assert_forbidden();
    app.post(&keys)
        .acting_as(&member)
        .json(json!({"name":"Not authorized"}))
        .await
        .assert_forbidden();
    let login = app
        .post("/login")
        .form([("email", owner.email.as_str()), ("password", "password")])
        .await;
    login.assert_authenticated_as(&owner);
    let created = app
        .post(&keys)
        .with_cookies_from(&login)
        .json(json!({"name":"Issue fixture","expires_in_days":7}))
        .await;
    created.assert_redirect_to(&keys);
    let shown = app.get(&keys).with_cookies_from(&created).await;
    let page = shown.assert_ok().assert_inertia();
    page.has_flash("feedbackKey");
    let token = page.page().flash["feedbackKey"].as_str().unwrap();
    let issued = FeedbackKey::first_where(FeedbackKey::project_id.eq(project.id))
        .await?
        .unwrap();
    assert_eq!(issued.secret_hash, hex::encode(Sha256::digest(token.as_bytes())));
    assert_eq!(issued.prefix, &token[..12]);
    app.get(&keys)
        .with_cookies_from(&shown)
        .await
        .assert_ok()
        .assert_inertia()
        .component("ideas/FeedbackKeys")
        .equals("keys.0.name", "Issue fixture")
        .missing_flash("feedbackKey")
        .missing("keys.0.secretHash");

    let intake = format!("/api/v1/projects/{}/feedback", project.id);
    let body = json!({"title":"Customer bug","kind":"bug","description":"Steps to reproduce", "project_id": other_project.id, "status":"accepted"});
    app.post(&intake).json(body.clone()).await.assert_status(401);
    app.post(format!("/api/v1/projects/{}/feedback", other_project.id))
        .header("Authorization", format!("Bearer {token}"))
        .json(body.clone())
        .await
        .assert_status(401);
    let result = app
        .post(&intake)
        .header("Authorization", format!("Bearer {token}"))
        .header("Idempotency-Key", "msg-1")
        .json(body.clone())
        .await;
    result.assert_status(201);
    let feedback_id = result.json()["id"].as_u64().unwrap();
    app.post(&intake)
        .header("Authorization", format!("Bearer {token}"))
        .header("Idempotency-Key", "msg-1")
        .json(body.clone())
        .await
        .assert_ok()
        .assert_json_path("id", feedback_id);
    let feedback = Idea::find(feedback_id).await?.unwrap();
    assert_eq!(feedback.project_id, Some(project.id));
    assert_eq!(feedback.status, "open");
    assert_eq!(feedback.author_id, None);
    app.get(format!("/ideas?project={}", project.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("ideas.0.source", "product")
        .equals("ideas.0.kind", "bug");
    app.get(format!("/ideas/{feedback_id}"))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.delete(format!("{keys}/{}", issued.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(&keys);
    app.post(&intake)
        .header("Authorization", format!("Bearer {token}"))
        .json(body)
        .await
        .assert_status(401);
    assert!(Idea::find(feedback_id).await?.is_some());
    Ok(())
}
