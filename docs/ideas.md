# Ideas and product feedback

Open **Ideas** from the header, an organization, or a project. The global inbox includes active ideas from scopes your account can see. The organization view includes its own ideas and those of its projects. The project view is limited to that project. Ideas without a scope are visible to all approved users.

Approved users can submit an idea and choose an accessible scope. Readers can add pros, cons, and unassigned tasks. An optional weight of 1–5 lets you compare the recorded impact on each side without replacing a human decision. Authors, owners, and scope managers can triage and assign tasks. Accepting an idea takes ownership. Assignees can update their own task status. Assignments are limited to eligible users in the idea's scope. Moving an idea out of a scoped inbox requires the relevant scope managers' permissions. Agent accounts and the original app's data are not part of this implementation.

## Add product feedback

A project manager opens its **Ideas → Feedback keys** and creates a key. The full value is shown once. Store it on the product's server, not in client-side JavaScript or a mobile binary. Keys expire and can be revoked without deleting the feedback already submitted.

Send JSON to `POST /api/v1/projects/{project_id}/feedback` with `Authorization: Bearer <key>`. The key only creates feedback for that project and cannot read ideas, assign work, or make decisions. A feedback item starts in **Needs triage**. The optional `kind` is `bug`, `feature`, or `feedback` (the default). An optional `Idempotency-Key` lets retries with the same credential return the original idea ID.

```sh
curl "$DEVOPTION_FEEDBACK_URL" \
  -H "Authorization: Bearer $DEVOPTION_FEEDBACK_KEY" \
  -H 'Idempotency-Key: ticket-7e1118' \
  --json '{"title":"Search misses exact matches","kind":"bug","description":"An exact search returned no results."}'
```

New feedback returns `201` with its idea ID. A replay returns `200` with the same ID. Missing, revoked, expired, or cross-project keys return `401`. Intake is rate-limited per key.
