import { Link } from '@inertiajs/react';
import { RepositoryNav } from '../../components/RepositoryNav';
import { AppLayout } from '../../layouts/AppLayout';
import { type ReleaseRepository, releaseBreadcrumbs } from './releaseTypes';

interface Artifact {
    id: number;
    runId: number;
    filename: string;
    role: string;
    digest: string;
    byteCount: number;
    promoted: boolean;
}

export default function Registry({ repository, artifacts }: { repository: ReleaseRepository; artifacts: Artifact[] }) {
    const base = '/' + repository.fullPath;
    return (
        <AppLayout
            title="Artifact registry"
            description="Download immutable build outputs and the evidence that goes with them."
            breadcrumbs={releaseBreadcrumbs(repository, { label: 'Registry' })}
        >
            <div className="space-y-4">
                <RepositoryNav base={base} current="Registry" />
                <section className="rounded-xl bg-surface p-3">
                    {artifacts.length === 0 ? (
                        <p className="p-3 text-sm text-muted">This repository has no registered artifacts yet.</p>
                    ) : (
                        <ul aria-label="Recent artifacts">
                            {artifacts.map((artifact) => (
                                <li
                                    key={artifact.id}
                                    className="grid gap-2 rounded-lg px-3 py-3 hover:bg-subtle/60 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-center"
                                >
                                    <div className="min-w-0">
                                        <a
                                            className="text-sm font-medium text-brand hover:underline"
                                            href={base + '/-/artifacts/' + artifact.id}
                                        >
                                            {artifact.filename}
                                        </a>
                                        <p className="mt-1 font-mono text-xs wrap-anywhere text-muted">
                                            sha256:{artifact.digest}
                                        </p>
                                    </div>
                                    <div className="flex flex-wrap items-center gap-3 text-xs">
                                        <Link
                                            className="text-muted hover:text-ink"
                                            href={base + '/-/pipelines/' + artifact.runId}
                                        >
                                            Run #{artifact.runId}
                                        </Link>
                                        <span className="rounded-md bg-subtle px-2 py-1">
                                            {artifact.promoted ? 'Production' : 'Testing'}
                                        </span>
                                    </div>
                                </li>
                            ))}
                        </ul>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
