import { Link, usePoll } from '@inertiajs/react';
import { RepositoryNav } from '../../components/RepositoryNav';
import { AppLayout } from '../../layouts/AppLayout';
import { PipelineRunDetails, PipelineStatus, type Run, type Selected } from './PipelineRunDetails';
import { type ReleaseRepository, releaseBreadcrumbs } from './releaseTypes';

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
                    <PipelineRunDetails
                        key={selected.run.id + ':' + selected.run.status}
                        initial={selected}
                        base={base}
                        canRetry={repository.canManage && templateEnabled}
                    />
                ) : (
                    <PipelineRuns runs={runs} url={url} />
                )}
            </div>
        </AppLayout>
    );
}

function PipelineRuns({ runs, url }: { runs: Run[]; url: string }) {
    usePoll(5000, { only: ['runs', 'blockedReason', 'templateEnabled'] });
    return (
        <section className="rounded-xl bg-surface p-3">
            {runs.length === 0 ? (
                <p className="p-3 text-sm text-muted">
                    No branch runs yet. The worker queues non-main branch heads when their template is enabled.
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
                                    <code className="ml-2 text-xs text-muted">{run.commit.slice(0, 12)}</code>
                                </span>
                                <span className="flex items-center gap-3">
                                    <span className="font-mono text-xs text-muted">#{run.id}</span>
                                    <PipelineStatus value={run.status} />
                                </span>
                            </Link>
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}
