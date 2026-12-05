import { Link } from '@inertiajs/react';

import { DeleteBranch } from '../../components/DeleteBranch';
import { RepositoryNav } from '../../components/RepositoryNav';
import { UnifiedDiff } from '../../components/UnifiedDiff';
import { formatAdminDate } from '../../components/admin/types';
import { AppLayout } from '../../layouts/AppLayout';
import { BranchPair, type MergeRequestSummary } from './mergeRequestTypes';
import { type ReleaseRepository, releaseBreadcrumbs } from './releaseTypes';

interface Changes {
    commits: { sourceSha: string; targetSha: string; baseSha: string };
    preview: { patch: string; truncated: boolean };
}

export default function MergeRequest({
    repository,
    mergeRequest,
    author,
    description,
    changes,
    unavailable,
    cleanupSha,
}: {
    repository: ReleaseRepository;
    mergeRequest: MergeRequestSummary;
    author: string | null;
    description: string | null;
    changes: Changes | null;
    unavailable: string | null;
    cleanupSha: string | null;
}) {
    const base = '/' + repository.fullPath;
    return (
        <AppLayout
            title={mergeRequest.title}
            breadcrumbs={releaseBreadcrumbs(
                repository,
                { label: 'Merge requests', href: base + '/-/merge-requests' },
                { label: '#' + mergeRequest.id },
            )}
        >
            <div className="space-y-4">
                <RepositoryNav base={base} current="Merge Requests" />
                <section aria-label="Merge request details" className="space-y-3 rounded-xl bg-surface p-5">
                    <div className="flex flex-wrap items-center gap-3">
                        <span className="rounded-md bg-success-bg px-2 py-1 text-xs font-medium capitalize text-success-text">
                            {mergeRequest.status}
                        </span>
                        <BranchPair source={mergeRequest.sourceBranch} target={mergeRequest.targetBranch} />
                    </div>
                    <p className="text-sm text-muted">
                        Opened{author ? ` by ${author}` : ''} · {formatAdminDate(mergeRequest.createdAt)}
                    </p>
                    {description && <p className="text-sm wrap-anywhere whitespace-pre-wrap">{description}</p>}
                    {cleanupSha && (
                        <div className="space-y-2">
                            <p className="text-sm text-success-text">The target contains the source branch tip.</p>
                            <DeleteBranch
                                url={`${base}/-/merge-requests/${mergeRequest.id}/source-branch`}
                                name={mergeRequest.sourceBranch}
                                sha={cleanupSha}
                                merged
                                label="Delete source branch"
                            />
                        </div>
                    )}
                </section>

                <section aria-labelledby="proposed-changes" className="overflow-hidden rounded-xl bg-surface">
                    <div className="space-y-1 px-5 py-3">
                        <h2 id="proposed-changes" className="font-semibold">
                            Proposed changes
                        </h2>
                        {changes && (
                            <p className="text-xs text-muted">
                                Comparing from common ancestor{' '}
                                <Link
                                    href={base + '/-/commit/' + changes.commits.baseSha}
                                    className="font-mono text-brand hover:underline"
                                >
                                    {changes.commits.baseSha.slice(0, 12)}
                                </Link>{' '}
                                to source commit{' '}
                                <Link
                                    href={base + '/-/commit/' + changes.commits.sourceSha}
                                    className="font-mono text-brand hover:underline"
                                >
                                    {changes.commits.sourceSha.slice(0, 12)}
                                </Link>
                                .
                            </p>
                        )}
                        {changes?.preview.truncated && (
                            <p className="text-xs text-warning-text">This diff is too large to show in full.</p>
                        )}
                    </div>
                    {changes?.preview.patch ? (
                        <UnifiedDiff patch={changes.preview.patch} />
                    ) : (
                        <p className="px-5 pb-4 text-sm text-muted">
                            {unavailable ??
                                (changes?.commits.baseSha === changes?.commits.sourceSha
                                    ? 'The target already contains all commits from the source branch.'
                                    : 'The source commits do not change any files.')}
                        </p>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
