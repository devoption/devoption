import { Link, router } from '@inertiajs/react';

import { AppSelect } from '../../components/AppSelect';
import { RepositoryNav } from '../../components/RepositoryNav';
import { formatAdminDate } from '../../components/admin/types';
import { AppLayout, type BreadcrumbItem } from '../../layouts/AppLayout';

interface AncestorLink {
    name: string;
    fullPath: string;
}

interface RepositoryDetail {
    id: number;
    name: string;
    slug: string;
    fullPath: string;
    kindLabel: string;
    projectName: string;
    projectUrl: string;
    ancestors: AncestorLink[];
}

interface BranchInfo {
    name: string;
    shortSha: string;
}

interface CommitInfo {
    sha: string;
    shortSha: string;
    subject: string;
    authorName: string;
    authorEmail: string;
    committedAt: string;
}

interface Props {
    repository: RepositoryDetail;
    branches: BranchInfo[];
    currentRef: string;
    commits: CommitInfo[];
}

export default function RepositoryCommits({ repository, branches, currentRef, commits }: Props) {
    const breadcrumbs: BreadcrumbItem[] = [
        { label: 'Dashboard', href: '/dashboard' },
        ...repository.ancestors.map((ancestor) => ({
            label: ancestor.name,
            href: `/${ancestor.fullPath}`,
        })),
        { label: repository.projectName, href: repository.projectUrl },
        { label: repository.name, href: `/${repository.fullPath}` },
        { label: 'Commits' },
    ];

    return (
        <AppLayout
            title={`Commits · ${repository.name}`}
            description={`Commit history on branch ${currentRef}`}
            breadcrumbs={breadcrumbs}
            actions={
                <Link
                    href={`/${repository.fullPath}/-/tree/${currentRef}`}
                    className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                >
                    Browse files
                </Link>
            }
        >
            <div className="space-y-6">
                <div className="flex flex-wrap items-center gap-2.5">
                    {branches.length > 0 && (
                        <AppSelect
                            aria-label="Branch"
                            value={currentRef}
                            options={branches.map(({ name }) => ({ value: name, label: name }))}
                            onValueChange={(branch) => router.visit(`/${repository.fullPath}/-/commits/${branch}`)}
                            size="compact"
                            tone="surface"
                            monospace
                        />
                    )}

                    <RepositoryNav base={`/${repository.fullPath}`} current="Commits" branch={currentRef} />
                </div>

                <div className="overflow-hidden rounded-xl bg-surface">
                    {commits.length === 0 ? (
                        <div className="px-6 py-12 text-center text-sm text-muted">No commits on this branch yet.</div>
                    ) : (
                        <div className="divide-y divide-line">
                            {commits.map((commit) => (
                                <div
                                    key={commit.sha}
                                    className="flex flex-wrap items-center justify-between gap-4 px-5 py-4"
                                >
                                    <div className="min-w-0">
                                        <p className="text-sm font-medium text-ink">{commit.subject}</p>
                                        <p className="mt-1 text-xs text-muted">
                                            <span className="font-medium text-ink">{commit.authorName}</span> (
                                            {commit.authorEmail}) · {formatAdminDate(commit.committedAt)}
                                        </p>
                                    </div>

                                    <span className="shrink-0 rounded-lg bg-canvas px-2.5 py-1 font-mono text-xs text-ink">
                                        {commit.shortSha}
                                    </span>
                                </div>
                            ))}
                        </div>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}
