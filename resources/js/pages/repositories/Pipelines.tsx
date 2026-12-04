import { Link, useForm, usePoll } from '@inertiajs/react';
import { RepositoryNav } from '../../components/RepositoryNav';
import { AppLayout } from '../../layouts/AppLayout';
import { type ReleaseRepository, releaseBreadcrumbs } from './releaseTypes';

interface Run {
    id: number;
    branch: string;
    commit: string;
    tree: string;
    status: string;
    message: string | null;
    templateRevision: number;
    updatedAt: string;
}

interface Artifact {
    id: number;
    role: string;
    filename: string;
    digest: string;
    bytes: number;
}

interface Selected {
    run: Run;
    artifacts: Artifact[];
    releases: { tag: string; releaseId: number }[];
}

function Status({ value }: { value: string }) {
    const tone = value === 'passed' ? 'text-success-text' : value === 'failed' ? 'text-danger' : 'text-muted';
    return <span className={'rounded-md bg-subtle px-2 py-1 text-xs font-medium capitalize ' + tone}>{value}</span>;
}

export default function RepositoryPipelines({
    repository,
    runs,
    selected,
    templateEnabled,
    blockedReason,
}: {
    repository: ReleaseRepository;
    runs: Run[];
    selected: Selected | null;
    templateEnabled: boolean;
    blockedReason: string | null;
}) {
    const base = '/' + repository.fullPath;
    const url = base + '/-/pipelines';
    const form = useForm({});
    usePoll(10000, { only: ['runs', 'selected', 'blockedReason', 'templateEnabled'] });
    return (
        <AppLayout
            title="Pipelines"
            description="Test and package branch commits before releasing them."
            breadcrumbs={releaseBreadcrumbs(
                repository,
                { label: 'Pipelines', href: url },
                ...(selected ? [{ label: 'Run ' + selected.run.id }] : []),
            )}
        >
            <div className="space-y-4">
                <RepositoryNav base={base} current="Pipelines" />
                {!templateEnabled && (
                    <p className="rounded-xl bg-subtle px-4 py-3 text-sm text-muted">
                        The global template for this repository type is not enabled.
                    </p>
                )}
                {blockedReason && (
                    <p className="rounded-xl bg-subtle px-4 py-3 text-sm text-warning-text">
                        <strong>Main release blocked.</strong> {blockedReason}
                    </p>
                )}
                {selected ? (
                    <section className="space-y-4 rounded-xl bg-surface p-5">
                        <div className="flex flex-wrap items-center justify-between gap-3">
                            <div>
                                <h2 className="font-semibold">
                                    Run {selected.run.id} <Status value={selected.run.status} />
                                </h2>
                                <p className="mt-2 font-mono text-xs wrap-anywhere text-muted">
                                    {selected.run.branch} · {selected.run.commit} · template rev{' '}
                                    {selected.run.templateRevision}
                                </p>
                            </div>
                            {repository.canManage && selected.run.status === 'failed' && templateEnabled && (
                                <button
                                    type="button"
                                    disabled={form.processing}
                                    onClick={() => form.post(url + '/' + selected.run.id + '/retry')}
                                    className="rounded-lg bg-subtle px-3 py-2 text-sm font-medium hover:bg-ink/10"
                                >
                                    Retry run
                                </button>
                            )}
                        </div>
                        {selected.run.message && <p className="text-sm text-muted">{selected.run.message}</p>}
                        {selected.releases.length > 0 && (
                            <div className="flex flex-wrap gap-2 text-sm">
                                Promoted to{' '}
                                {selected.releases.map((release) => (
                                    <Link
                                        className="font-medium text-brand hover:underline"
                                        key={release.releaseId}
                                        href={base + '/-/releases/' + release.releaseId}
                                    >
                                        {release.tag}
                                    </Link>
                                ))}
                            </div>
                        )}
                        <div className="rounded-lg bg-subtle/60 p-3">
                            <h3 className="mb-1 text-sm font-medium">Artifacts and reports</h3>
                            {selected.artifacts.length === 0 ? (
                                <p className="text-sm text-muted">No outputs have been stored for this run.</p>
                            ) : (
                                <ul>
                                    {selected.artifacts.map((artifact) => (
                                        <li
                                            key={artifact.id}
                                            className="flex flex-wrap items-center justify-between gap-2 rounded-md px-2 py-2 text-sm hover:bg-surface/70"
                                        >
                                            <a
                                                className="font-medium text-brand hover:underline"
                                                href={base + '/-/artifacts/' + artifact.id}
                                            >
                                                {artifact.filename}
                                            </a>
                                            <code className="text-xs text-muted" title={artifact.digest}>
                                                sha256:{artifact.digest.slice(0, 14)}
                                            </code>
                                        </li>
                                    ))}
                                </ul>
                            )}
                        </div>
                    </section>
                ) : (
                    <section className="rounded-xl bg-surface p-3">
                        {runs.length === 0 ? (
                            <p className="p-3 text-sm text-muted">
                                No branch runs yet. The worker queues non-main branch heads when their template is
                                enabled.
                            </p>
                        ) : (
                            <ul aria-label="Recent pipeline runs">
                                {runs.map((run) => (
                                    <li key={run.id}>
                                        <Link
                                            href={url + '/' + run.id}
                                            className="flex flex-wrap items-center justify-between gap-2 rounded-lg px-3 py-2.5 hover:bg-subtle"
                                        >
                                            <span className="min-w-0 text-sm">
                                                <span className="font-semibold">{run.branch}</span>{' '}
                                                <code className="ml-2 text-xs text-muted">
                                                    {run.commit.slice(0, 12)}
                                                </code>
                                            </span>
                                            <span className="flex items-center gap-3">
                                                <span className="font-mono text-xs text-muted">#{run.id}</span>
                                                <Status value={run.status} />
                                            </span>
                                        </Link>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </section>
                )}
            </div>
        </AppLayout>
    );
}
