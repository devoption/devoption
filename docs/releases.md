# Repository releases

A Git tag is a named Git ref. A release is a DevOption record of a particular version of one repository. It records the tag name, exact tag object ID, peeled commit ID, publisher, and publication time. The tag can move or disappear through Git without changing the release. One release can be published per tag name in a repository. Publishing does not start a build or deploy anything.

## Available now

From a repository's **Tags** tab, create a lightweight tag at the displayed head of a branch, or use an existing Git tag that points to a commit. You can also push an annotated tag over the repository's normal Git transport. Open **Releases** to publish from a tag and optionally supply a title, Markdown notes, and a repository-relative documentation path such as `docs` or `README.md`. People who can view the repository can view its releases. Only repository managers can create tags or publish releases in the UI.

Pinned documentation is copied from the selected commit into the release, not loaded from a branch or from the current tag. The release page can browse the snapshotted Markdown and plain-text files. It does not run a docs generator, render raw HTML, or serve images and other assets. The snapshot accepts up to 64 regular UTF-8 Markdown or text files, 128 KiB per file and 512 KiB total. It does not follow symlinks or submodules. The Git IDs are fixed, but this record does not by itself protect Git objects against garbage collection if they become unreachable.

## Commit and release convention

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for every commit message. Write the subject as a useful summary for the release notes. Preserve issue and pull request references in the commit when applicable. If a PR is squash-merged, its final commit must carry the highest-impact change type, any breaking-change information, and the references that would otherwise be lost.

The agreed workflow is **merge into `main` → create a `vMAJOR.MINOR.PATCH` tag → publish a release from that tag**. The tag points at the exact result of that merge, not the tip of `main` when the automation happens to run. Each merge gets its own version and release. Retrying the same merge or processing the tag again must not create a second version or release, and automation never moves a published version tag.

Compute the next [Semantic Version](https://semver.org/spec/v2.0.0.html) from the commits that landed since the previous release on `main`. Use the highest applicable bump:

- **Major** for a breaking change marked by `!` before the subject separator or a `BREAKING CHANGE:` footer.
- **Minor** for a `feat` when there is no breaking change.
- **Patch** for a `fix` or any merge without a major or minor signal. This patch floor is a project convention so docs-, test-, or maintenance-only merges still get a release.

Choose the starting version explicitly when enabling automation for a repository that has no prior release. The pipeline worker validates merged commit messages for release calculation and tags and publishes verified candidates. It does not enforce commit format before a merge, build on `main`, or deploy. See [pipeline promotion](pipelines.md#promote-without-rebuilding).

## Artifact contract

The [internal artifact registry](pipelines.md) now links pipeline outputs to releases by digest. The rest of this section describes future imports, multi-artifact roles, and deployments.

The release is independent of how an artifact is built. Pipeline promotion attaches the verified output from the internal registry today. An existing signed Linux app bundle can be [deployed explicitly to a prepared node](infrastructure.md#deploy-an-application-release). Manually attaching an externally built artifact and assigning multiple artifact roles are not implemented.

- **Identity.** Store an attachment from the release ID to an artifact record with a registry identity, repository and immutable digest. Use a named slot such as `web` or `worker` and record the kind, media type, platform and size when available. Versions and image tags are display metadata, not deployable identifiers. The registry owns the blobs and manifests. The release owns its attachment history.
- **Verification.** Resolve and verify the digest at the registry and enforce the actor's attach and artifact access permissions. Where provenance is available, verify that it identifies the same repository and commit as the release. Show what is verified, missing, or mismatched. Keep SBOMs and scan results scoped to artifact digests so a new report does not change the artifact.
- **Promotion.** Allow append-only attachments until the deployable set is sealed. Seal a manifest of slots and digests before the first promotion. Promote that exact manifest to an existing target without following a branch, resolving a mutable image tag, or rebuilding. A changed artifact needs a new release version or an explicitly versioned manifest. Decide that versioning policy before enabling deployments.
- **Retention.** Keep referenced artifacts available while any release or deployment depends on them. Before adding build-from-release, retain the exact source commit independently of mutable refs, for example under a protected server-managed ref, and define its cleanup and backup behavior.

Publishing the source release and making it eligible for deployment are separate events. A release with no artifacts is valid and is not a deployable bundle.

## Automatic release notes and future work-item references

Automatic releases save release notes from the Conventional Commits used for versioning, with commit IDs and breaking-change annotations. A merge wrapper is not listed again when its individual changes are listed. Grouping by change type and rich source links remain improvements.

Ideas are available, but releases do not yet include Idea or task references. A future integration should include only work items explicitly linked to the shipped commits or merged changes. Use the same Git range as the release notes. For the first release or a divergent branch, show the chosen baseline rather than assuming that the latest release by date is its ancestor.

Deduplicate by stable change and work-item IDs. Snapshot the release-visible titles, summaries, and references so later tracker edits cannot rewrite the historical changelog. Keep privileged metadata and internal comments out, and enforce access when following back-links. The optional human-written note can add context or an announcement, but the shipped-change list should be generated without a second round of data entry. When no linked work items exist, show the available change evidence and make the missing links apparent.
