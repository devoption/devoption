import { Link } from '@inertiajs/react';

import { RepositoryNav } from '../../components/RepositoryNav';
import { formatAdminDate } from '../../components/admin/types';
import { AppLayout } from '../../layouts/AppLayout';
import { BranchPair, type MergeRequestSummary, newRequestButton } from './mergeRequestTypes';
import { type ReleaseRepository, releaseBreadcrumbs } from './releaseTypes';

export default function MergeRequests({
    repository,
    requests,
    older,
    canOpen,
}: {
    repository: ReleaseRepository;
    requests: MergeRequestSummary[];
    older: number | null;
    canOpen: boolean;
}) {
    const base = '/' + repository.fullPath;
    const url = base + '/-/merge-requests';
    return (
        <AppLayout
            title="Merge requests"
            description="Propose and review changes from branches in this repository."
            breadcrumbs={releaseBreadcrumbs(repository, { label: 'Merge requests' })}
            actions={
                canOpen && (
                    <Link className={newRequestButton} href={url + '/new'}>
                        New merge request
                    </Link>
                )
            }
        >
            <div className="space-y-4">
                <RepositoryNav base={base} current="Merge Requests" />
                {requests.length === 0 ? (
                    <div className="rounded-xl bg-surface px-5 py-9 text-center">
                        <h2 className="font-semibold">No merge requests yet</h2>
                        <p className="mt-1 text-sm text-muted">
                            Push a branch, then open a request to show what you want to merge.
                        </p>
                    </div>
                ) : (
                    <ul aria-label="Merge requests" className="space-y-1 rounded-xl bg-surface p-2">
                        {requests.map((request) => (
                            <li key={request.id}>
                                <Link
                                    href={url + '/' + request.id}
                                    className="group flex flex-wrap items-center justify-between gap-2 rounded-lg px-4 py-3 hover:bg-subtle focus-visible:outline-2 focus-visible:outline-brand"
                                >
                                    <div className="min-w-0 space-y-1">
                                        <p className="text-sm font-semibold wrap-anywhere text-ink group-hover:text-brand">
                                            {request.title}
                                        </p>
                                        <BranchPair source={request.sourceBranch} target={request.targetBranch} />
                                    </div>
                                    <span className="flex flex-wrap items-center gap-2 text-xs text-muted">
                                        <span>
                                            #{request.id} · {formatAdminDate(request.createdAt)}
                                        </span>
                                        <span className="rounded-md bg-success-bg px-2 py-1 font-medium capitalize text-success-text">
                                            {request.status}
                                        </span>
                                    </span>
                                </Link>
                            </li>
                        ))}
                    </ul>
                )}
                {older !== null && (
                    <Link href={url + '?before=' + older} className="text-sm font-medium text-brand hover:underline">
                        Older requests
                    </Link>
                )}
            </div>
        </AppLayout>
    );
}
