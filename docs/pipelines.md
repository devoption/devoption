# Branch pipelines and the artifact registry

DevOption manages two global pipeline templates in **Admin → Pipelines**. Repositories inherit the matching template by type. The administrator chooses a digest-pinned worker image, a timeout, and whether the template is enabled. Step scripts are maintained by DevOption, not editable as shell snippets through the admin UI. Changes apply to newly queued runs. Each run records the template revision, worker image, commit, and Git tree.

| Template | Testing package |
| --- | --- |
| Laravel Rust App | Separate Linux ARM64 and x86-64 tarballs. Each contains `bin/app`, public files, built frontend assets when applicable, and views |
| Laravel Rust Crate / Library | A local `.crate` created and verified by Cargo, without publishing to any package index |

Both templates run Rustfmt, Clippy, Rust tests and doctests, and Rust coverage. The app template also runs the repository's frontend lint, typecheck, and test scripts if defined, and requires the frontend build to succeed for an npm app. Runs record nextest JUnit, doctest output, LLVM coverage JSON, logs, a CycloneDX SBOM, and a Trivy vulnerability report. The vulnerability report describes supported dependency lockfiles using the scanner database in the pinned image. Findings are reported, not used as a severity gate. Scanner failure fails the run.

## Operate the worker

1. Run the application migrations against the intended development or server database.
2. Use a dedicated, non-root worker account with a local Docker daemon on an isolated Linux host. The worker process needs the same database and access to the managed Git and artifact data. The current Git storage path is `storage/repositories` under the worker's working directory. Set `DEVOPTION_PIPELINE_STORAGE` to an absolute path shared by the web app and worker, outside any publicly served directory. Keep the filesystem private and include blobs and metadata in backups.
3. Load a reviewed worker image identified by registry path and digest. It needs a matching Rust toolchain with rustfmt, Clippy and LLVM tools, cargo-nextest, cargo-llvm-cov, Trivy, jq, a POSIX shell and tar. App images also need Node and npm when the app uses npm. Prewarm locked sources for the repositories using that template at `/opt/cargo` and `/opt/npm-cache` and Trivy's vulnerability database at `/opt/trivy`. These directories must be usable by the container's numeric non-root user. For app templates, use a Debian-compatible base and set `WITH_LINUX_APP_TARGETS=1` when building the recipe below, or install both GNU Rust targets and the target-specific C linker and sysroot in your own image. Add target sysroot libraries for any native dependencies. Rust tests, doctests and coverage run on the worker’s native architecture. Both application binaries must build and match their declared architectures before the run can pass. Refresh dependencies and scanner data by rolling the pinned worker image. The [starter worker recipe](../ops/pipeline-worker/Dockerfile) can prewarm one trusted project so the first build can be exercised. Use a clean Git archive as the build context and provide reviewed digest-pinned `TOOLCHAIN_IMAGE` and `TRIVY_IMAGE` references plus exact `NEXTEST_VERSION` and `LLVM_COV_VERSION` arguments. Do not send a checkout containing credentials or local configuration as the context.
4. Give the worker access to an existing RSA or EC PEM signing key through `DEVOPTION_PIPELINE_SIGNING_KEY`. This is a worker-only environment variable. The private key is not mounted into containers or stored in the database or registry.
5. Enable the desired template, then run the worker and supervise it as a separate service. For a locally built image, enter its immutable `sha256:…` image ID in the admin form. No external image registry is required.

```sh
cargo run --locked -- pipeline:work --first-tag v0.1.0
```

Use `--once` for one reconciliation and at most one build. The worker intentionally starts no jobs until a template is enabled and its prerequisites are present. It reconciles hosted branch heads, independent of whether they were pushed via SSH or HTTP. A rapid update or delete between reconciliations can supersede a branch head. There is currently one worker per registry, and a restart marks interrupted runs failed so a repository manager can retry them. Use the **Pipelines** tab to inspect runs and the **Registry** tab to download outputs. The artifact registry stores immutable build outputs by digest. The Registry tab groups released artifacts by version and testing artifacts by pipeline run. Released library packages are also available through the [Cargo sparse index](#consume-a-released-crate). There is no OCI Distribution endpoint.

Builds use the pinned tree archive and run in disposable containers without network access, registry credentials, signing keys, Docker sockets, or the rest of the server filesystem. A job with uncached dependencies or a remote test-service dependency fails. Use isolated worker storage with its own capacity limit. The worker signs a manifest of the digests and source identity outside the build container. The manifest, detached signature, and public key are downloadable alongside the reports.

## Follow a run

Open a run from the repository's **Pipelines** tab. While it is queued or running, the detail view polls for status and output every two seconds in the foreground. Jobs appear as the runner starts them. Select a job to read its own log, or **All output** for the combined log. Turn off **Follow output** to read an earlier section without snapping back to the end. The final status, artifacts and reports appear without a page reload.

The viewer shows the latest 64 KiB of the selected output. Once archived, the complete captured log (up to 8 MiB per run) can be downloaded. Historical runs show job results and logs when their recorded output is available. Job labels come from the runner's log and are informational. The worker's final status and signed output still determine release eligibility.

## Read reports

A completed pipeline, its Registry group, and any release promoted from it show counts for SBOM components, vulnerability findings, Rust line coverage, and Rust tests. Select a summary to inspect package versions, finding severity and fix versions, file-level coverage, or Nextest suites and doctest results. Reports reflect the historical build and its scanner database, not a fresh scan. Missing and unreadable reports are marked separately from reports with zero findings or tests. The browser previews up to 2,000 rows per report list. Original files remain downloadable.

## Promote without rebuilding

The worker records the current `main` head when it first sees a repository with an enabled template. Let it establish that baseline before the first intended release. Existing history is not retroactively released. New first-parent commits on `main` are processed in order. A squash or merge commit represents one merge, while a multi-commit fast-forward or rebase is seen as multiple commits. Use a squash or merge commit when releasing a multi-commit change as one version. Only test candidates from the same repository, with the exact merged tree and active template revision, are eligible. The worker verifies the stored bytes and signature before it creates the version tag.

If conflict resolution or parallel work changes the merge tree, promotion stays blocked. To avoid that, bring the branch up to date with `main`, let its pipeline pass, and merge without changing the tested tree. DevOption reports mismatches after the merge. It does not enforce merge gates.

The worker creates the tag at the exact merge result, publishes generated notes, and links the same run and digests to the release. Retrying does not create another version for the same commit, and production promotion does not copy, mutate, or rebuild the artifact. The source docs are snapshotted from `docs` or a root `README.md` when available within release limits. App promotion requires and attaches both signed packages from that same run. New deployments select the digest for the node’s architecture. Existing releases keep the original single-architecture package. Production in the registry means **attached to a release**. Promotion does not start a deployment. See [deploy an application release](infrastructure.md#deploy-an-application-release) for the separate release action. Ephemeral environments are not implemented.

## Consume a released crate

The lead package version in `Cargo.toml` must equal the version planned for the release (for example, `0.1.1` for release `v0.1.1`). Set it on the feature branch **before** running the release-candidate pipeline. The worker reads the normalized manifest from the tested `.crate`, validates the version and reserves the package name for its repository, then indexes that exact signed package when the release is recorded. Versions are never overwritten. Testing outputs are not indexed, and pre-existing releases are not backfilled.

Use the configuration shown on a library repository's **Registry** tab in the consuming project's `.cargo/config.toml`. It identifies the owning organization's authenticated index. The consumer needs a **Read Cargo packages** token from **Settings → Profile** and access to the source repository. Git-only tokens do not grant Cargo access. Configure the token with Cargo's credential provider or inject `CARGO_REGISTRIES_DEVOPTION_TOKEN` in your development environment without checking it into source control.

```sh
cargo add example-crate@=0.1.0 --registry devoption
cargo build --locked
```

The sparse endpoint supports dependency resolution and downloads, not direct `cargo publish` or `cargo search`. The publishing path is release promotion. The existing pipeline jobs remain offline and need the consuming project's locked dependencies preloaded. Installing a registry client does not enable network or credentials inside a build job.
