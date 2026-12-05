import { Link } from '@inertiajs/react';

import { PipelineReports } from '../../components/PipelineReports';
import { type DeploymentDetails, ReleaseDeployments } from '../../components/ReleaseDeployments';
import { RepositoryMarkdown } from '../../components/RepositoryMarkdown';
import { RepositoryNav } from '../../components/RepositoryNav';
import { formatAdminDate } from '../../components/admin/types';
import { AppLayout } from '../../layouts/AppLayout';
import { type ReleaseRepository, type ReleaseSummary, releaseBreadcrumbs } from './releaseTypes';

interface Documentation {
    sourcePath: string;
    files: string[];
    selected: { path: string; content: string };
}

interface PublishedRelease extends ReleaseSummary {
    tagObjectSha: string;
    notes: string | null;
    documentation: Documentation | null;
    promoted: { runId: number; artifacts: { id: number; filename: string; digest: string }[] } | null;
}

function docPathForLink(href: string, currentPath: string): string | undefined {
    if (!href || href.startsWith('#')) return undefined;
    const origin = 'https://release-docs.invalid';
    try {
        const current = currentPath.split('/').map(encodeURIComponent).join('/');
        const target = new URL(href, `${origin}/${current}`);
        if (target.origin === origin) return decodeURIComponent(target.pathname.slice(1));
    } catch {
        return undefined;
    }
}

function ReleaseMarkdown({
    text,
    documentation,
    releaseUrl,
}: {
    text: string;
    documentation?: Documentation;
    releaseUrl: string;
}) {
    return (
        <RepositoryMarkdown
            text={text}
            resolveLink={(href) => {
                if (!documentation) return undefined;
                const path = docPathForLink(href, documentation.selected.path);
                return path && documentation.files.includes(path)
                    ? `${releaseUrl}?doc=${encodeURIComponent(path)}#release-docs`
                    : undefined;
            }}
        />
    );
}

export default function RepositoryRelease({
    repository,
    release,
    deployments,
}: {
    repository: ReleaseRepository;
    release: PublishedRelease;
    deployments: DeploymentDetails | null;
}) {
    const base = `/${repository.fullPath}`;
    const releasesUrl = `${base}/-/releases`;
    const releaseUrl = `${releasesUrl}/${release.id}`;
    const docs = release.documentation;

    return (
        <AppLayout
            title={release.title}
            description={`Release in ${repository.name}`}
            breadcrumbs={releaseBreadcrumbs(
                repository,
                { label: 'Releases', href: releasesUrl },
                { label: release.tagName },
            )}
        >
            <div className="space-y-5">
                <RepositoryNav base={base} current="Releases" />
                <section className="space-y-4 rounded-xl bg-surface p-5 sm:p-6" aria-labelledby="release-overview">
                    <h2 id="release-overview" className="text-base font-semibold">
                        Release details
                    </h2>
                    <dl className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                        <div className="min-w-0">
                            <dt className="text-xs text-muted">Git tag</dt>
                            <dd className="mt-1 font-mono text-sm wrap-anywhere">{release.tagName}</dd>
                        </div>
                        <div className="min-w-0">
                            <dt className="text-xs text-muted">Pinned commit</dt>
                            <dd className="mt-1 font-mono text-sm wrap-anywhere">{release.commitSha}</dd>
                        </div>
                        {release.tagObjectSha !== release.commitSha && (
                            <div className="min-w-0">
                                <dt className="text-xs text-muted">Tag object</dt>
                                <dd className="mt-1 font-mono text-sm wrap-anywhere">{release.tagObjectSha}</dd>
                            </div>
                        )}
                        <div>
                            <dt className="text-xs text-muted">Published</dt>
                            <dd className="mt-1 text-sm">
                                <time dateTime={release.createdAt}>{formatAdminDate(release.createdAt)}</time>
                            </dd>
                        </div>
                    </dl>
                </section>

                <section
                    className="space-y-3 rounded-xl bg-surface/65 p-5 sm:p-6"
                    aria-labelledby="release-notes-heading"
                >
                    <h2 id="release-notes-heading" className="text-base font-semibold">
                        Release notes
                    </h2>
                    {release.notes ? (
                        <ReleaseMarkdown text={release.notes} releaseUrl={releaseUrl} />
                    ) : (
                        <p className="text-sm text-muted">No notes were added for this release.</p>
                    )}
                </section>

                {release.promoted && (
                    <section
                        className="space-y-3 rounded-xl bg-surface/65 p-5 sm:p-6"
                        aria-labelledby="release-artifacts"
                    >
                        <div>
                            <h2 id="release-artifacts" className="text-base font-semibold">
                                Production artifacts
                            </h2>
                            <p className="mt-1 text-sm text-muted">
                                Promoted unchanged from{' '}
                                <Link
                                    className="text-brand hover:underline"
                                    href={base + '/-/pipelines/' + release.promoted.runId}
                                >
                                    pipeline #{release.promoted.runId}
                                </Link>
                                .
                            </p>
                        </div>
                        <section aria-labelledby="release-reports" className="space-y-2">
                            <h3 id="release-reports" className="text-sm font-semibold">
                                Reports
                            </h3>
                            <PipelineReports
                                key={release.promoted.runId}
                                url={base + '/-/pipelines/' + release.promoted.runId + '/reports'}
                            />
                        </section>
                        <ul className="space-y-2">
                            {release.promoted.artifacts.map((artifact) => (
                                <li
                                    key={artifact.id}
                                    className="flex flex-wrap items-center justify-between gap-2 text-sm"
                                >
                                    <a
                                        className="font-medium text-brand hover:underline"
                                        href={base + '/-/artifacts/' + artifact.id}
                                    >
                                        {artifact.filename}
                                    </a>
                                    <code className="text-xs wrap-anywhere text-muted" title={artifact.digest}>
                                        sha256:{artifact.digest.slice(0, 14)}
                                    </code>
                                </li>
                            ))}
                        </ul>
                    </section>
                )}
                {deployments && (
                    <ReleaseDeployments releaseUrl={releaseUrl} repositoryUrl={base} details={deployments} />
                )}
                <section
                    id="release-docs"
                    className="scroll-mt-24 space-y-4 rounded-xl bg-surface/65 p-5 sm:p-6"
                    aria-labelledby="release-docs-heading"
                >
                    <div>
                        <h2 id="release-docs-heading" className="text-base font-semibold">
                            Pinned documentation
                        </h2>
                        {docs ? (
                            <p className="mt-1 text-sm text-muted">
                                Snapshot of <code className="wrap-anywhere">{docs.sourcePath}</code> at{' '}
                                <code>{release.commitSha.slice(0, 12)}</code>.
                            </p>
                        ) : (
                            <p className="mt-1 text-sm text-muted">No documentation was attached to this release.</p>
                        )}
                    </div>
                    {docs && (
                        <div className="grid gap-4 md:grid-cols-[minmax(11rem,16rem)_minmax(0,1fr)]">
                            <nav
                                aria-label="Documentation files"
                                className="max-h-72 overflow-y-auto rounded-lg bg-subtle/60 p-1"
                            >
                                <ul>
                                    {docs.files.map((path) => (
                                        <li key={path}>
                                            <Link
                                                href={`${releaseUrl}?doc=${encodeURIComponent(path)}#release-docs`}
                                                aria-current={path === docs.selected.path ? 'page' : undefined}
                                                className={`block rounded-md px-3 py-2 font-mono text-xs wrap-anywhere focus-visible:outline-2 focus-visible:outline-brand ${path === docs.selected.path ? 'bg-surface font-medium text-ink' : 'text-muted hover:text-ink'}`}
                                            >
                                                {path}
                                            </Link>
                                        </li>
                                    ))}
                                </ul>
                            </nav>
                            <div className="min-w-0 space-y-4 rounded-lg bg-surface px-4 py-3 sm:px-5">
                                <p className="font-mono text-xs wrap-anywhere text-muted">{docs.selected.path}</p>
                                {docs.selected.path.toLowerCase().endsWith('.txt') ? (
                                    <pre className="text-sm leading-6 wrap-anywhere whitespace-pre-wrap">
                                        {docs.selected.content}
                                    </pre>
                                ) : (
                                    <ReleaseMarkdown
                                        text={docs.selected.content}
                                        documentation={docs}
                                        releaseUrl={releaseUrl}
                                    />
                                )}
                            </div>
                        </div>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
