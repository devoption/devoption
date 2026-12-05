import { Link } from '@inertiajs/react';
import { useState } from 'react';

import { formatAdminDate } from '../../components/admin/types';
import { AppLayout, type BreadcrumbItem } from '../../layouts/AppLayout';

interface AncestorLink {
    name: string;
    fullPath: string;
}

interface ProjectRepositoryCard {
    id: number;
    name: string;
    slug: string;
    fullPath: string;
    kind: 'laravel_rust_app' | 'laravel_rust_library';
    kindLabel: string;
    kindShortLabel: string;
    defaultBranch: string;
    description: string | null;
    sshCloneUrl: string;
    httpCloneUrl: string;
    branchesCount: number;
    latestCommitSha: string | null;
    latestCommitSubject: string | null;
    createdAt: string;
}

interface ProjectDetail {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    createdAt: string;
    organizationName: string;
    organizationFullPath: string;
    repositoriesCount: number;
    isSupportView: boolean;
    canManage: boolean;
    canDelete: boolean;
    ancestors: AncestorLink[];
}

interface Props {
    project: ProjectDetail;
    repositories: ProjectRepositoryCard[];
}

export default function ProjectShow({ project, repositories }: Props) {
    const [copiedId, setCopiedId] = useState<number | null>(null);

    const appsCount = repositories.filter((repo) => repo.kind === 'laravel_rust_app').length;
    const cratesCount = repositories.filter((repo) => repo.kind === 'laravel_rust_library').length;

    const projectBase = `/${project.organizationFullPath}/-/projects/${project.slug}`;

    const breadcrumbs: BreadcrumbItem[] = [
        { label: 'Dashboard', href: '/dashboard' },
        ...project.ancestors.map((ancestor) => ({
            label: ancestor.name,
            href: `/${ancestor.fullPath}`,
        })),
        { label: project.name },
    ];

    function copyClone(repo: ProjectRepositoryCard) {
        void navigator.clipboard?.writeText(repo.sshCloneUrl);
        setCopiedId(repo.id);
        setTimeout(() => setCopiedId((prev) => (prev === repo.id ? null : prev)), 2000);
    }

    return (
        <AppLayout
            title={project.name}
            description={project.description ?? `Project in ${project.organizationName}`}
            breadcrumbs={breadcrumbs}
            actions={
                <>
                    <Link
                        href={`/ideas?project=${project.id}`}
                        className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                    >
                        Ideas
                    </Link>
                    {project.canManage ? (
                        <>
                            <Link
                                href={`${projectBase}/repositories/new`}
                                className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                            >
                                Add repository
                            </Link>
                            <Link
                                href={`${projectBase}/deployment-targets`}
                                className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                            >
                                Deployment targets
                            </Link>
                            <Link
                                href={`${projectBase}/settings`}
                                className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                            >
                                Project settings
                            </Link>
                        </>
                    ) : undefined}
                </>
            }
        >
            <div className="space-y-8">
                {project.isSupportView && (
                    <div className="rounded-xl bg-warning-bg px-4 py-3 text-sm text-warning-text">
                        Viewing <span className="font-semibold">{project.name}</span> with platform{' '}
                        <span className="font-semibold">Support access</span>.
                    </div>
                )}

                <section aria-label="Project metrics" className="grid gap-4 sm:grid-cols-3">
                    <div className="rounded-xl bg-surface p-5">
                        <p className="text-xs font-medium uppercase tracking-wider text-muted">Repositories</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-ink">
                            {project.repositoriesCount}
                        </p>
                        <p className="mt-1 text-xs text-muted">Git repositories in this project</p>
                    </div>

                    <div className="rounded-xl bg-surface p-5">
                        <p className="text-xs font-medium uppercase tracking-wider text-muted">Laravel Rust Apps</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-ink">{appsCount}</p>
                        <p className="mt-1 text-xs text-muted">Deployable web applications</p>
                    </div>

                    <div className="rounded-xl bg-surface p-5">
                        <p className="text-xs font-medium uppercase tracking-wider text-muted">Cargo Libraries</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-ink">{cratesCount}</p>
                        <p className="mt-1 text-xs text-muted">Shared crates & packages</p>
                    </div>
                </section>

                <section aria-label="Repositories" className="space-y-4">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <div>
                            <h2 className="text-base font-semibold text-ink">Git repositories</h2>
                            <p className="mt-0.5 text-sm text-muted">
                                Each repository lives at its clean namespace path under /{project.organizationFullPath}.
                            </p>
                        </div>

                        {project.canManage && (
                            <Link
                                href={`${projectBase}/repositories/new`}
                                className="rounded-lg bg-brand-subtle px-3.5 py-2 text-xs font-medium text-brand transition hover:bg-brand hover:text-brand-foreground"
                            >
                                Add repository
                            </Link>
                        )}
                    </div>

                    {repositories.length === 0 ? (
                        <div className="rounded-xl bg-surface px-6 py-14 text-center">
                            <p className="text-sm font-medium text-ink">No repositories in this project yet</p>
                            <p className="mt-1 text-xs text-muted">
                                Add a Laravel Rust app or Cargo library repository to start committing code.
                            </p>
                            {project.canManage && (
                                <div className="mt-5">
                                    <Link
                                        href={`${projectBase}/repositories/new`}
                                        className="inline-flex rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                                    >
                                        Add first repository
                                    </Link>
                                </div>
                            )}
                        </div>
                    ) : (
                        <div className="space-y-3">
                            {repositories.map((repo) => (
                                <div key={repo.id} className="rounded-xl bg-surface p-5">
                                    <div className="flex flex-wrap items-start justify-between gap-4">
                                        <div className="min-w-0 flex-1">
                                            <div className="flex flex-wrap items-center gap-2.5">
                                                <Link
                                                    href={`/${repo.fullPath}`}
                                                    className="text-base font-semibold text-ink transition hover:text-brand"
                                                >
                                                    {repo.name}
                                                </Link>
                                                <span
                                                    className={`rounded-full px-2.5 py-0.5 text-xs font-medium ${
                                                        repo.kind === 'laravel_rust_app'
                                                            ? 'bg-brand-subtle text-brand'
                                                            : 'bg-subtle text-ink'
                                                    }`}
                                                >
                                                    {repo.kindLabel}
                                                </span>
                                                <span className="rounded-md bg-canvas px-2 py-0.5 font-mono text-xs text-muted">
                                                    {repo.defaultBranch}
                                                </span>
                                            </div>

                                            <p className="mt-1 font-mono text-xs text-muted">/{repo.fullPath}</p>

                                            {repo.description && (
                                                <p className="mt-2 text-sm text-muted">{repo.description}</p>
                                            )}

                                            <div className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted">
                                                {repo.latestCommitSha ? (
                                                    <span>
                                                        Latest:{' '}
                                                        <span className="font-mono text-ink">
                                                            {repo.latestCommitSha}
                                                        </span>{' '}
                                                        — {repo.latestCommitSubject}
                                                    </span>
                                                ) : (
                                                    <span>Empty repository</span>
                                                )}
                                                <span>
                                                    {repo.branchesCount}{' '}
                                                    {repo.branchesCount === 1 ? 'branch' : 'branches'}
                                                </span>
                                                <span>Created {formatAdminDate(repo.createdAt)}</span>
                                            </div>
                                        </div>

                                        <div className="flex flex-wrap items-center gap-2">
                                            <button
                                                type="button"
                                                onClick={() => copyClone(repo)}
                                                className="rounded-lg bg-canvas px-3 py-2 font-mono text-xs text-muted transition hover:text-ink"
                                                title={repo.sshCloneUrl}
                                            >
                                                {copiedId === repo.id ? 'Copied SSH URL' : repo.sshCloneUrl}
                                            </button>

                                            {project.canManage && (
                                                <Link
                                                    href={`/${repo.fullPath}/-/settings`}
                                                    className="rounded-lg bg-subtle px-3 py-2 text-xs font-medium text-ink transition hover:bg-ink/10"
                                                >
                                                    Settings
                                                </Link>
                                            )}

                                            <Link
                                                href={`/${repo.fullPath}`}
                                                className="rounded-lg bg-brand-subtle px-3.5 py-2 text-xs font-medium text-brand transition hover:bg-brand hover:text-brand-foreground"
                                            >
                                                Browse code
                                            </Link>
                                        </div>
                                    </div>
                                </div>
                            ))}
                        </div>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
