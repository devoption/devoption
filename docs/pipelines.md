# Branch pipelines and the artifact registry

DevOption manages two global pipeline templates in **Admin → Pipelines**. Repositories inherit the matching template by type. The administrator chooses a digest-pinned worker image, a timeout, and whether the template is enabled. Step scripts are maintained by DevOption, not editable as shell snippets through the admin UI. Changes apply to newly queued runs. Each run records the template revision, worker image, commit, and Git tree.

| Template | Testing package |
| --- | --- |
| Laravel Rust App | Linux tarball with one root application executable at `bin/app`, checked-in public files, built frontend assets when applicable, and views |
| Laravel Rust Crate / Library | A local `.crate` created and verified by Cargo, without publishing to any package index |

Both templates run Rustfmt, Clippy, Rust tests and doctests, and Rust coverage. The app template also runs the repository's frontend lint, typecheck, and test scripts if defined, and requires the frontend build to succeed for an npm app. Runs record nextest JUnit, doctest output, LLVM coverage JSON, logs, a CycloneDX SBOM, and a Trivy vulnerability report. The vulnerability report describes supported dependency lockfiles using the scanner database in the pinned image. Findings are reported, not used as a severity gate. Scanner failure fails the run.

## Operate the worker

1. Run the application migrations against the intended development or server database.
2. Use a dedicated, non-root worker account with a local Docker daemon on an isolated Linux host. The worker process needs the same database and access to the managed Git and artifact data. The current Git storage path is `storage/repositories` under the worker's working directory. Set `DEVOPTION_PIPELINE_STORAGE` to an absolute path shared by the web app and worker, outside any publicly served directory. Keep the filesystem private and include blobs and metadata in backups.
3. Load a reviewed worker image identified by registry path and digest. It needs a matching Rust toolchain with rustfmt, Clippy and LLVM tools, cargo-nextest, cargo-llvm-cov, Trivy, jq, a POSIX shell and tar. App images also need Node and npm when the app uses npm. Prewarm locked sources for the repositories using that template at `/opt/cargo` and `/opt/npm-cache` and Trivy's vulnerability database at `/opt/trivy`. These directories must be usable by the container's numeric non-root user. Refresh dependencies and scanner data by rolling the pinned worker image. The [starter worker recipe](../ops/pipeline-worker/Dockerfile) can prewarm one trusted project so the first build can be exercised. Use a clean Git archive as the build context and provide reviewed digest-pinned `TOOLCHAIN_IMAGE` and `TRIVY_IMAGE` references plus exact `NEXTEST_VERSION` and `LLVM_COV_VERSION` arguments. Do not send a checkout containing credentials or local configuration as the context.
4. Give the worker access to an existing RSA or EC PEM signing key through `DEVOPTION_PIPELINE_SIGNING_KEY`. This is a worker-only environment variable. The private key is not mounted into containers or stored in the database or registry.
5. Enable the desired template, then run the worker and supervise it as a separate service. For a locally built image, enter its immutable `sha256:…` image ID in the admin form. No external image registry is required.

```sh
cargo run --locked -- pipeline:work --first-tag v0.1.0
```

Use `--once` for one reconciliation and at most one build. The worker intentionally starts no jobs until a template is enabled and its prerequisites are present. It reconciles hosted branch heads, independent of whether they were pushed via SSH or HTTP. A rapid update or delete between reconciliations can supersede a branch head. There is currently one worker per registry, and a restart marks interrupted runs failed so a repository manager can retry them. Use the **Pipelines** tab to inspect runs and the **Registry** tab to download outputs. The registry is DevOption's content-addressed store, not a Cargo index or OCI Distribution endpoint.

Builds use the pinned tree archive and run in disposable containers without network access, registry credentials, signing keys, Docker sockets, or the rest of the server filesystem. A job with uncached dependencies or a remote test-service dependency fails. Use isolated worker storage with its own capacity limit. The worker signs a manifest of the digests and source identity outside the build container. The manifest, detached signature, and public key are downloadable alongside the reports.

## Promote without rebuilding

The worker records the current `main` head when it first sees a repository with an enabled template. Let it establish that baseline before the first intended release. Existing history is not retroactively released. New first-parent commits on `main` are processed in order. A squash or merge commit represents one merge, while a multi-commit fast-forward or rebase is seen as multiple commits. Use a squash or merge commit when releasing a multi-commit change as one version. Only test candidates from the same repository, with the exact merged tree and active template revision, are eligible. The worker verifies the stored bytes and signature before it creates the version tag.

If conflict resolution or parallel work changes the merge tree, promotion stays blocked. To avoid that, bring the branch up to date with `main`, let its pipeline pass, and merge without changing the tested tree. Before PR checks exist, DevOption reports mismatches after the merge rather than preventing the merge.

The worker creates the tag at the exact merge result, publishes generated notes, and links the same run and digests to the release. Retrying does not create another version for the same commit, and production promotion does not copy, mutate, or rebuild the artifact. The source docs are snapshotted from `docs` or a root `README.md` when available within release limits. Production in the registry means **attached to a release**. Nothing is deployed, and ephemeral environments are not part of this implementation.
