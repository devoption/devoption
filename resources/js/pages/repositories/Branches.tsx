import { Link } from '@inertiajs/react';

import { DeleteBranch } from '../../components/DeleteBranch';
import { RepositoryNav } from '../../components/RepositoryNav';
import { formatAdminDate } from '../../components/admin/types';
import { AppLayout } from '../../layouts/AppLayout';
import { type ReleaseRepository, releaseBreadcrumbs } from './releaseTypes';

interface Branch {
    name: string;
    sha: string;
    committedAt: string;
    protected: boolean;
    merged: boolean;
    canDelete: boolean;
}

export default function Branches({
    repository,
    inventory,
}: {
    repository: ReleaseRepository;
    inventory: { branches: Branch[]; truncated: boolean };
}) {
    const base = '/' + repository.fullPath;
    const branches = [...inventory.branches].sort(
        (a, b) => Number(b.name === repository.defaultBranch) - Number(a.name === repository.defaultBranch),
    );

    return (
        <AppLayout
            title="Branches"
            description="See branch tips, check what has merged, and remove branches you no longer need."
            breadcrumbs={releaseBreadcrumbs(repository, { label: 'Branches' })}
        >
            <div className="space-y-4">
                <RepositoryNav base={base} current="Branches" />
                {inventory.truncated && (
                    <p className="text-sm text-warning-text">This list shows the most recently updated branches.</p>
                )}
                <section className="rounded-xl bg-surface p-2">
                    {branches.length === 0 ? (
                        <p className="px-4 py-5 text-sm text-muted">No branches have been pushed yet.</p>
                    ) : (
                        <ul aria-label="Hosted branches" className="space-y-1">
                            {branches.map((branch) => (
                                <li
                                    key={branch.name}
                                    className="flex flex-wrap items-start justify-between gap-3 rounded-lg px-3 py-3 hover:bg-subtle/60"
                                >
                                    <div className="min-w-0 space-y-1">
                                        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                                            <Link
                                                href={`${base}/-/commits/${branch.name.split('/').map(encodeURIComponent).join('/')}`}
                                                className="font-mono text-sm font-semibold wrap-anywhere text-brand hover:underline"
                                            >
                                                {branch.name}
                                            </Link>
                                            {branch.protected ? (
                                                <span className="text-xs text-muted">
                                                    {branch.name === repository.defaultBranch
                                                        ? 'Default · Protected'
                                                        : 'Protected'}
                                                </span>
                                            ) : branch.merged ? (
                                                <span className="text-xs text-success-text">
                                                    Merged into {repository.defaultBranch}
                                                </span>
                                            ) : (
                                                <span className="text-xs text-muted">Not verified merged</span>
                                            )}
                                        </div>
                                        <p className="text-xs text-muted">
                                            <Link
                                                href={base + '/-/commit/' + branch.sha}
                                                className="font-mono hover:text-brand hover:underline"
                                            >
                                                {branch.sha.slice(0, 12)}
                                            </Link>
                                            {' · '}
                                            {formatAdminDate(branch.committedAt)}
                                        </p>
                                    </div>
                                    {repository.canManage && branch.canDelete && (
                                        <DeleteBranch
                                            url={base + '/-/branches'}
                                            name={branch.name}
                                            sha={branch.sha}
                                            merged={branch.merged}
                                        />
                                    )}
                                </li>
                            ))}
                        </ul>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
