import { Link } from '@inertiajs/react';

import { RepositoryNav } from '../../components/RepositoryNav';
import { UnifiedDiff } from '../../components/UnifiedDiff';
import { formatAdminDate } from '../../components/admin/types';
import { AppLayout } from '../../layouts/AppLayout';
import { type ReleaseRepository, releaseBreadcrumbs } from './releaseTypes';

interface CommitDiff {
    sha: string;
    shortSha: string;
    subject: string;
    authorName: string;
    authorEmail: string;
    committedAt: string;
    parents: string[];
    patch: string;
    truncated: boolean;
}

export default function RepositoryCommit({
    repository,
    commit,
}: {
    repository: ReleaseRepository;
    commit: CommitDiff;
}) {
    const base = '/' + repository.fullPath;
    const history = base + '/-/commits';

    return (
        <AppLayout
            title={`Commit ${commit.shortSha} · ${repository.name}`}
            breadcrumbs={releaseBreadcrumbs(
                repository,
                { label: 'Commits', href: history },
                { label: commit.shortSha },
            )}
        >
            <div className="space-y-4">
                <RepositoryNav base={base} current="Commits" />
                <section aria-label="Commit details" className="space-y-3 rounded-xl bg-surface p-5">
                    <div>
                        <h2 className="text-lg font-semibold wrap-anywhere">{commit.subject || 'No commit message'}</h2>
                        <p className="mt-1 text-sm wrap-anywhere text-muted">
                            <span className="font-medium text-ink">{commit.authorName}</span> ({commit.authorEmail}) ·{' '}
                            {formatAdminDate(commit.committedAt)}
                        </p>
                    </div>
                    <div className="flex flex-wrap gap-x-5 gap-y-2 text-xs text-muted">
                        <span className="wrap-anywhere">
                            Commit <code className="text-ink">{commit.sha}</code>
                        </span>
                        {commit.parents.length > 0 && (
                            <span className="flex flex-wrap items-baseline gap-2">
                                {commit.parents.length === 1 ? 'Parent' : 'Parents'}
                                {commit.parents.map((sha) => (
                                    <Link
                                        className="font-mono text-brand hover:underline"
                                        href={base + '/-/commit/' + sha}
                                        key={sha}
                                    >
                                        {sha.slice(0, 12)}
                                    </Link>
                                ))}
                            </span>
                        )}
                    </div>
                </section>
                <section aria-labelledby="commit-changes" className="overflow-hidden rounded-xl bg-surface">
                    <div className="px-5 py-3">
                        <h2 id="commit-changes" className="font-semibold">
                            Changes
                        </h2>
                        {commit.parents.length !== 1 && (
                            <p className="mt-1 text-xs text-muted">
                                {commit.parents.length > 1 ? 'Compared with the first parent.' : 'Initial commit.'}
                            </p>
                        )}
                        {commit.truncated && (
                            <p className="mt-1 text-xs text-warning-text">
                                This diff is too large to show in full. View it locally with{' '}
                                <code>git show {commit.shortSha}</code>.
                            </p>
                        )}
                    </div>
                    {commit.patch ? (
                        <UnifiedDiff patch={commit.patch} />
                    ) : (
                        <p className="px-5 pb-4 text-sm text-muted">This commit did not change any files.</p>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
