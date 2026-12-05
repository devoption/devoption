import { Link } from '@inertiajs/react';
import { type ReactNode, useState } from 'react';

import { PipelineReports } from '../../components/PipelineReports';
import { RepositoryNav } from '../../components/RepositoryNav';
import { AppLayout } from '../../layouts/AppLayout';
import { type ReleaseRepository, releaseBreadcrumbs } from './releaseTypes';

interface Artifact {
    id: number;
    filename: string;
    digest: string;
    crateName: string | null;
    crateVersion: string | null;
}

interface RunArtifacts {
    runId: number;
    artifacts: Artifact[];
}

interface ReleasedArtifacts extends RunArtifacts {
    releaseId: number;
    tag: string;
}

interface TestingArtifacts extends RunArtifacts {
    branch: string;
    commitSha: string;
}

export default function Registry({
    repository,
    released,
    testing,
    cargoIndex,
    beforeRelease,
    beforeRun,
    olderRelease,
    olderRun,
}: {
    repository: ReleaseRepository;
    released: ReleasedArtifacts[];
    testing: TestingArtifacts[];
    cargoIndex: string | null;
    beforeRelease: number | null;
    beforeRun: number | null;
    olderRelease: number | null;
    olderRun: number | null;
}) {
    const base = '/' + repository.fullPath;

    function pageUrl(section: 'released' | 'testing', cursor: number | null) {
        const query = new URLSearchParams();
        const release = section === 'released' ? cursor : beforeRelease;
        const run = section === 'testing' ? cursor : beforeRun;
        if (release !== null) query.set('before_release', String(release));
        if (run !== null) query.set('before_run', String(run));
        return base + '/-/artifacts' + (query.size ? '?' + query.toString() : '') + '#' + section;
    }

    return (
        <AppLayout
            title="Artifact registry"
            description="Download release packages and their reports, or inspect outputs from a test run."
            breadcrumbs={releaseBreadcrumbs(repository, { label: 'Registry' })}
        >
            <div className="space-y-6">
                <RepositoryNav base={base} current="Registry" />
                {cargoIndex && (
                    <details className="rounded-xl bg-surface px-4 py-3">
                        <summary className="cursor-pointer text-sm font-semibold">Connect Cargo</summary>
                        <div className="mt-3 space-y-2">
                            <p className="text-sm text-muted">
                                Use a Read Cargo packages token to fetch released crates.
                            </p>
                            <pre className="overflow-x-auto rounded-lg bg-canvas px-3 py-2.5 text-xs">
                                <code>{`[registries.devoption]\nindex = "${cargoIndex}"\ncredential-provider = "cargo:token"`}</code>
                            </pre>
                            <Link href="/settings/profile#tokens" className="text-sm text-brand hover:underline">
                                Manage access tokens
                            </Link>
                        </div>
                    </details>
                )}
                <section id="released" aria-labelledby="released-heading" className="scroll-mt-4 space-y-2">
                    <h2 id="released-heading" className="font-semibold">
                        Released versions
                    </h2>
                    {released.length === 0 && <p className="text-sm text-muted">No release artifacts on this page.</p>}
                    {released.map((group, index) => (
                        <Group key={group.releaseId} base={base} group={group} initiallyOpen={index === 0}>
                            <code className="font-semibold">{group.tag}</code>
                        </Group>
                    ))}
                    <PageLinks
                        label="versions"
                        newer={beforeRelease === null ? null : pageUrl('released', null)}
                        older={olderRelease === null ? null : pageUrl('released', olderRelease)}
                    />
                </section>
                <section id="testing" aria-labelledby="testing-heading" className="scroll-mt-4 space-y-2">
                    <div>
                        <h2 id="testing-heading" className="font-semibold">
                            Testing runs
                        </h2>
                        <p className="text-sm text-muted">Outputs not attached to a release.</p>
                    </div>
                    {testing.length === 0 && <p className="text-sm text-muted">No testing artifacts on this page.</p>}
                    {testing.map((group, index) => (
                        <Group
                            key={group.runId}
                            base={base}
                            group={group}
                            initiallyOpen={!released.length && index === 0}
                        >
                            <span className="font-semibold">Run #{group.runId}</span>
                            <code className="text-xs wrap-anywhere text-muted">
                                {group.branch} · {group.commitSha.slice(0, 12)}
                            </code>
                        </Group>
                    ))}
                    <PageLinks
                        label="runs"
                        newer={beforeRun === null ? null : pageUrl('testing', null)}
                        older={olderRun === null ? null : pageUrl('testing', olderRun)}
                    />
                </section>
            </div>
        </AppLayout>
    );
}

function Group({
    base,
    group,
    initiallyOpen,
    children,
}: {
    base: string;
    group: RunArtifacts | ReleasedArtifacts;
    initiallyOpen: boolean;
    children: ReactNode;
}) {
    const count = group.artifacts.length;
    const [opened, setOpened] = useState(initiallyOpen);
    return (
        <details
            open={initiallyOpen}
            onToggle={(event) => {
                if (event.currentTarget.open) setOpened(true);
            }}
            className="group rounded-xl bg-surface"
        >
            <summary className="flex cursor-pointer list-none flex-wrap items-center justify-between gap-2 rounded-xl px-4 py-3 text-sm hover:bg-subtle focus-visible:outline-2 focus-visible:outline-brand [&::-webkit-details-marker]:hidden">
                <span className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
                    <svg
                        aria-hidden="true"
                        className="size-4 shrink-0 text-muted transition-transform group-open:rotate-90"
                        viewBox="0 0 16 16"
                        fill="none"
                    >
                        <path
                            d="m6 4 4 4-4 4"
                            stroke="currentColor"
                            strokeWidth="1.5"
                            strokeLinecap="round"
                            strokeLinejoin="round"
                        />
                    </svg>
                    {children}
                </span>
                <span className="shrink-0 text-xs text-muted">
                    {count} {count === 1 ? 'file' : 'files'}
                </span>
            </summary>
            <div className="px-4 pb-2">
                <div className="flex flex-wrap gap-3 px-2 pt-1 pb-2 text-xs">
                    {'releaseId' in group && (
                        <Link className="text-brand hover:underline" href={base + '/-/releases/' + group.releaseId}>
                            Release notes
                        </Link>
                    )}
                    <Link className="text-brand hover:underline" href={base + '/-/pipelines/' + group.runId}>
                        View pipeline run
                    </Link>
                </div>
                {opened && (
                    <div className="pb-3">
                        <PipelineReports url={base + '/-/pipelines/' + group.runId + '/reports'} />
                    </div>
                )}
                <ul aria-label="Artifact downloads">
                    {group.artifacts.map((artifact) => (
                        <li
                            key={artifact.id}
                            className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 rounded-lg px-2 py-2 hover:bg-subtle/60"
                        >
                            <a
                                className="text-sm font-medium wrap-anywhere text-brand hover:underline"
                                href={base + '/-/artifacts/' + artifact.id}
                            >
                                {artifact.crateName
                                    ? `${artifact.crateName} @ ${artifact.crateVersion}`
                                    : artifact.filename}
                            </a>
                            <code className="text-xs wrap-anywhere text-muted" title={'sha256:' + artifact.digest}>
                                sha256:{artifact.digest}
                            </code>
                        </li>
                    ))}
                </ul>
            </div>
        </details>
    );
}

function PageLinks({ label, newer, older }: { label: string; newer: string | null; older: string | null }) {
    if (!newer && !older) return null;
    return (
        <div className="flex flex-wrap gap-3 pt-1 text-sm font-medium text-brand">
            {newer && (
                <Link className="hover:underline" href={newer}>
                    Newest {label}
                </Link>
            )}
            {older && (
                <Link className="hover:underline" href={older}>
                    Older {label}
                </Link>
            )}
        </div>
    );
}
