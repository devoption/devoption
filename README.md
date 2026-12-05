# DevOption v2

DevOption is a self-hosted software factory for individuals and teams. This branch is the second-generation workspace, built with Laravel for Rust, PostgreSQL, Inertia, and React. It brings hosted Git, CI, artifact distribution, releases, and project feedback into one application.

## What works today

| Area | Available in v2 |
| --- | --- |
| Repositories | Host Git repositories in organizations and projects. Clone and push over SSH or HTTPS, browse files and rendered READMEs, inspect commit diffs, open and review merge requests, and clean up branches. Merge changes with Git. |
| Pipelines | Run globally managed templates for Laravel Rust apps and Rust libraries. Follow jobs and logs in the browser and inspect test results, code coverage, SBOMs, and vulnerability reports. |
| Registry and releases | Group artifacts by testing run or release version. Promote the exact tested and signed artifact without rebuilding. Consume released crates from an authenticated Cargo sparse index. Releases can pin repository documentation and include generated notes. |
| Infrastructure | Define shared and dedicated clusters, grant project placement access, enroll prepared Linux nodes, and deploy a signed release to one prepared, compatible systemd node. |
| Ideas | Triage ideas across the workspace, an organization, or a project. Record pros and cons, assign tasks to users, and accept product feedback through project-scoped keys. |
| Administration | Create and approve users, assign roles, and use audited read-only support sessions. Configure public registration, required two-factor authentication, Google sign-in, and SMTP delivery for system email. |

Registry promotion attaches a verified artifact to a release. Deployments are a separate, explicit action on the release page. This checkpoint does not create ephemeral environments. There is no OCI endpoint, in-app merge action, or agent task assignment.

## Run locally

You need Git, PostgreSQL, Rust 1.99 or newer with Rustfmt and Clippy, and a Node version supported by [package.json](package.json) (for example, Node 24.11+ on the Node 24 line).

```sh
git clone --branch v2 https://github.com/devoption/devoption.git
cd devoption
npm ci
cp .env.example .env
```

Create an empty local PostgreSQL database. Set `DATABASE_URL` in `.env` to its connection string and set `APP_URL` to the URL you will use to open DevOption. For a new installation, generate the app key before running migrations. Keep the key and `.env` out of version control. Preserve the existing app key when upgrading.

```sh
cargo run --locked -- key:generate
cargo run --locked -- migrate
npm run build
cargo run --locked -- serve
```

Open the configured app URL (default `http://localhost:8000`) and register the first account. It starts pending. From another terminal in the checkout, grant the Admin role to that account:

```sh
cargo run --locked -- user:make-admin you@example.com
```

Run `cargo run --locked -- queue:work` in a separate terminal to process background mail. For Git over SSH, run `cargo run --locked -- git:ssh-serve`; the embedded server defaults to loopback port 2222. Builds use a separate Docker-backed pipeline worker. Follow the worker guide before enabling a pipeline template. System email logs locally until a delivery provider is configured.

## Guides

- [Branch pipelines, artifact reports, and Cargo registry](docs/pipelines.md)
- [Tags, releases, and pinned documentation](docs/releases.md)
- [Application infrastructure](docs/infrastructure.md)
- [Ideas and product feedback](docs/ideas.md)
- [Authentication settings](docs/authentication.md) and [support impersonation](docs/impersonation.md)
- [System email](docs/system-email.md)
- [Changelog](CHANGELOG.md)

## Development checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
npm run types:check
npm run check
npm run build
```

See [AGENTS.md](AGENTS.md) for project conventions. [MIT license](LICENSE.md).
