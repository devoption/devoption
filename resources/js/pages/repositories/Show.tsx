import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import { AppSelect } from '../../components/AppSelect';
import { RepositoryMarkdown } from '../../components/RepositoryMarkdown';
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
    kind: 'laravel_rust_app' | 'laravel_rust_library';
    kindLabel: string;
    kindShortLabel: string;
    defaultBranch: string;
    description: string | null;
    sshCloneUrl: string;
    httpCloneUrl: string;
    organizationName: string;
    organizationFullPath: string;
    projectName: string;
    projectSlug: string;
    projectUrl: string;
    isSupportView: boolean;
    canManage: boolean;
    canPush: boolean;
    canDelete: boolean;
    ancestors: AncestorLink[];
    createdAt: string;
}

interface BranchInfo {
    name: string;
    shortSha: string;
    subject: string;
    committedAt: string;
}

interface TreeEntry {
    name: string;
    path: string;
    kind: string;
    mode: string;
    size: number | null;
}

interface BlobView {
    path: string;
    name: string;
    size: number;
    isBinary: boolean;
    truncated: boolean;
    content: string | null;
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
    currentPath: string;
    isEmpty: boolean;
    entries: TreeEntry[];
    blob: BlobView | null;
    readme: BlobView | null;
    latestCommit: CommitInfo | null;
}

function formatBytes(bytes: number | null): string {
    if (bytes === null) {
        return '';
    }
    if (bytes < 1024) {
        return `${bytes} B`;
    }
    if (bytes < 1024 * 1024) {
        return `${(bytes / 1024).toFixed(1)} KB`;
    }
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export default function RepositoryShow({
    repository,
    branches,
    currentRef,
    currentPath,
    isEmpty,
    entries,
    blob,
    readme,
    latestCommit,
}: Props) {
    const [cloneMode, setCloneMode] = useState<'ssh' | 'https'>('ssh');
    const [copiedClone, setCopiedClone] = useState(false);
    const [copiedFile, setCopiedFile] = useState(false);

    const activeCloneUrl = cloneMode === 'ssh' ? repository.sshCloneUrl : repository.httpCloneUrl;

    const breadcrumbs: BreadcrumbItem[] = [
        { label: 'Dashboard', href: '/dashboard' },
        ...repository.ancestors.map((ancestor) => ({
            label: ancestor.name,
            href: `/${ancestor.fullPath}`,
        })),
        { label: repository.projectName, href: repository.projectUrl },
        { label: repository.name },
    ];

    const pathSegments = currentPath ? currentPath.split('/') : [];

    function readmeLink(href: string) {
        if (!href || href.startsWith('#')) return undefined;
        const origin = 'https://readme.invalid';
        try {
            const target = new URL(href, origin);
            if (target.origin !== origin) return undefined;
            const path = decodeURIComponent(target.pathname).replace(/^\/+|\/+$/g, '');
            const segments = path ? path.split('/') : [];
            if (segments.some((segment) => !segment || segment === '.' || segment === '..')) return undefined;
            const kind =
                !path ||
                target.pathname.endsWith('/') ||
                entries.some((entry) => entry.path === path && entry.kind === 'tree')
                    ? 'tree'
                    : 'blob';
            const encodedPath = segments.map(encodeURIComponent).join('/');
            return `/${repository.fullPath}/-/${kind}/${currentRef}${encodedPath ? '/' + encodedPath : ''}`;
        } catch {
            return undefined;
        }
    }

    function copyCloneUrl() {
        void navigator.clipboard?.writeText(activeCloneUrl);
        setCopiedClone(true);
        setTimeout(() => setCopiedClone(false), 2000);
    }

    function copyFileContent() {
        if (!blob?.content) {
            return;
        }
        void navigator.clipboard?.writeText(blob.content);
        setCopiedFile(true);
        setTimeout(() => setCopiedFile(false), 2000);
    }

    function switchBranch(nextBranch: string) {
        router.visit(`/${repository.fullPath}/-/tree/${nextBranch}`);
    }

    return (
        <AppLayout
            title={repository.name}
            description={repository.description ?? `${repository.kindLabel} · /${repository.fullPath}`}
            breadcrumbs={breadcrumbs}
            actions={
                <>
                    <span
                        className={`rounded-full px-3 py-1.5 text-xs font-medium ${
                            repository.kind === 'laravel_rust_app' ? 'bg-brand-subtle text-brand' : 'bg-subtle text-ink'
                        }`}
                    >
                        {repository.kindLabel}
                    </span>
                    {repository.canManage && (
                        <Link
                            href={`/${repository.fullPath}/-/settings`}
                            className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                        >
                            Settings
                        </Link>
                    )}
                    {repository.canPush && branches.length > 1 && currentRef !== repository.defaultBranch && (
                        <Link
                            href={`/${repository.fullPath}/-/merge-requests/new?source=${encodeURIComponent(currentRef)}`}
                            className="rounded-lg bg-brand px-4 py-2 text-sm font-semibold text-brand-foreground transition hover:bg-brand-hover"
                        >
                            New merge request
                        </Link>
                    )}
                </>
            }
        >
            <div className="space-y-6">
                {repository.isSupportView && (
                    <div className="rounded-xl bg-warning-bg px-4 py-3 text-sm text-warning-text">
                        Viewing <span className="font-semibold">{repository.fullPath}</span> with platform{' '}
                        <span className="font-semibold">Support access</span>.
                    </div>
                )}

                <div className="flex flex-wrap items-center justify-between gap-4">
                    <div className="flex flex-wrap items-center gap-2.5">
                        {branches.length > 0 ? (
                            <AppSelect
                                aria-label="Branch"
                                value={currentRef}
                                options={branches.map(({ name }) => ({ value: name, label: name }))}
                                onValueChange={switchBranch}
                                size="compact"
                                tone="surface"
                                monospace
                            />
                        ) : (
                            <span className="rounded-lg bg-surface px-3.5 py-2.5 font-mono text-sm text-muted">
                                {repository.defaultBranch}
                            </span>
                        )}

                        <RepositoryNav base={`/${repository.fullPath}`} current="Files" branch={currentRef} />
                    </div>

                    <div className="flex flex-wrap items-center gap-2 rounded-xl bg-surface p-1.5">
                        <div className="flex items-center rounded-lg bg-subtle/70 p-0.5 text-xs font-medium">
                            <button
                                type="button"
                                onClick={() => setCloneMode('ssh')}
                                className={`rounded-md px-2.5 py-1 transition ${
                                    cloneMode === 'ssh' ? 'bg-surface text-ink shadow-xs' : 'text-muted hover:text-ink'
                                }`}
                            >
                                SSH
                            </button>
                            <button
                                type="button"
                                onClick={() => setCloneMode('https')}
                                className={`rounded-md px-2.5 py-1 transition ${
                                    cloneMode === 'https'
                                        ? 'bg-surface text-ink shadow-xs'
                                        : 'text-muted hover:text-ink'
                                }`}
                            >
                                HTTPS
                            </button>
                        </div>

                        <code className="max-w-xs truncate px-2 font-mono text-xs text-ink sm:max-w-md">
                            {activeCloneUrl}
                        </code>

                        <button
                            type="button"
                            onClick={copyCloneUrl}
                            className="rounded-lg bg-brand px-3 py-1.5 text-xs font-medium text-brand-foreground transition hover:bg-brand-hover"
                        >
                            {copiedClone ? 'Copied' : 'Copy'}
                        </button>
                    </div>
                </div>

                {pathSegments.length > 0 && (
                    <nav aria-label="Repository path" className="flex flex-wrap items-center gap-1.5 text-sm">
                        <Link
                            href={`/${repository.fullPath}/-/tree/${currentRef}`}
                            className="font-mono font-semibold text-brand hover:underline"
                        >
                            {repository.slug}
                        </Link>
                        {pathSegments.map((segment, index) => {
                            const segmentPath = pathSegments.slice(0, index + 1).join('/');
                            const isLast = index === pathSegments.length - 1;
                            return (
                                <span key={segmentPath} className="inline-flex items-center gap-1.5">
                                    <span className="text-muted">/</span>
                                    {isLast ? (
                                        <span className="font-mono font-medium text-ink">{segment}</span>
                                    ) : (
                                        <Link
                                            href={`/${repository.fullPath}/-/tree/${currentRef}/${segmentPath}`}
                                            className="font-mono text-muted transition hover:text-brand"
                                        >
                                            {segment}
                                        </Link>
                                    )}
                                </span>
                            );
                        })}
                    </nav>
                )}

                {isEmpty ? (
                    <div className="rounded-xl bg-surface p-8">
                        <h2 className="text-base font-semibold text-ink">This repository is empty</h2>
                        <p className="mt-1 text-sm text-muted">
                            Push your first commit to{' '}
                            <span className="font-mono text-ink">{repository.defaultBranch}</span> to populate this
                            repository.
                        </p>
                        <pre className="mt-4 overflow-x-auto rounded-xl bg-canvas p-4 font-mono text-xs leading-relaxed text-ink">
                            {`git init --initial-branch=${repository.defaultBranch}
git remote add origin ${repository.sshCloneUrl}
git add .
git commit -m "Initial commit"
git push -u origin ${repository.defaultBranch}`}
                        </pre>
                    </div>
                ) : blob ? (
                    <div className="overflow-hidden rounded-xl bg-surface">
                        <div className="flex flex-wrap items-center justify-between gap-3 bg-subtle/45 px-5 py-3.5">
                            <div className="flex items-center gap-3">
                                <span className="font-mono text-sm font-medium text-ink">{blob.name}</span>
                                <span className="text-xs text-muted">{formatBytes(blob.size)}</span>
                                {blob.content && (
                                    <span className="text-xs text-muted">{blob.content.split('\n').length} lines</span>
                                )}
                                {blob.truncated && (
                                    <span className="rounded-full bg-warning-bg px-2 py-0.5 text-[11px] font-medium text-warning-text">
                                        Truncated preview
                                    </span>
                                )}
                            </div>

                            {blob.content && (
                                <button
                                    type="button"
                                    onClick={copyFileContent}
                                    className="rounded-lg bg-subtle px-3 py-1.5 text-xs font-medium text-ink transition hover:bg-ink/10"
                                >
                                    {copiedFile ? 'Copied' : 'Copy file'}
                                </button>
                            )}
                        </div>

                        {blob.isBinary || blob.content === null ? (
                            <div className="px-6 py-12 text-center text-sm text-muted">
                                Binary file ({formatBytes(blob.size)}) — preview not available.
                            </div>
                        ) : (
                            <div className="overflow-x-auto p-4 font-mono text-xs leading-6">
                                <table className="w-full border-collapse">
                                    <tbody>
                                        {blob.content.split('\n').map((line, index) => (
                                            <tr key={index} className="hover:bg-subtle/35">
                                                <td className="w-12 pr-4 text-right text-muted/60 select-none">
                                                    {index + 1}
                                                </td>
                                                <td className="whitespace-pre text-ink">{line || ' '}</td>
                                            </tr>
                                        ))}
                                    </tbody>
                                </table>
                            </div>
                        )}
                    </div>
                ) : (
                    <>
                        <div className="overflow-hidden rounded-xl bg-surface">
                            {latestCommit && (
                                <div className="flex flex-wrap items-center justify-between gap-3 bg-subtle/45 px-5 py-3.5 text-xs">
                                    <div className="flex min-w-0 items-center gap-2.5">
                                        <span className="font-medium text-ink">{latestCommit.authorName}</span>
                                        <span className="truncate text-muted">{latestCommit.subject}</span>
                                    </div>
                                    <div className="flex shrink-0 items-center gap-3 text-muted">
                                        <Link
                                            href={`/${repository.fullPath}/-/commits/${currentRef}`}
                                            className="rounded-md bg-canvas px-2 py-1 font-mono text-ink transition hover:text-brand"
                                        >
                                            {latestCommit.shortSha}
                                        </Link>
                                        <span>{formatAdminDate(latestCommit.committedAt)}</span>
                                    </div>
                                </div>
                            )}

                            <div className="divide-y divide-line">
                                {pathSegments.length > 0 && (
                                    <Link
                                        href={
                                            pathSegments.length > 1
                                                ? `/${repository.fullPath}/-/tree/${currentRef}/${pathSegments.slice(0, -1).join('/')}`
                                                : `/${repository.fullPath}/-/tree/${currentRef}`
                                        }
                                        className="flex items-center gap-3 px-5 py-3 font-mono text-sm text-muted transition hover:bg-subtle/30 hover:text-ink"
                                    >
                                        ..
                                    </Link>
                                )}

                                {entries.map((entry) => {
                                    const isDir = entry.kind === 'tree';
                                    const href = isDir
                                        ? `/${repository.fullPath}/-/tree/${currentRef}/${entry.path}`
                                        : `/${repository.fullPath}/-/blob/${currentRef}/${entry.path}`;

                                    return (
                                        <Link
                                            key={entry.path}
                                            href={href}
                                            className="flex items-center justify-between gap-4 px-5 py-3 text-sm transition hover:bg-subtle/30"
                                        >
                                            <span className="flex min-w-0 items-center gap-3">
                                                {isDir ? (
                                                    <svg
                                                        className="size-4 shrink-0 text-brand"
                                                        viewBox="0 0 24 24"
                                                        fill="currentColor"
                                                        aria-hidden="true"
                                                    >
                                                        <path d="M19.5 21a3 3 0 0 0 3-3v-4.5a3 3 0 0 0-3-3h-15a3 3 0 0 0-3 3V18a3 3 0 0 0 3 3h15ZM1.5 10.146V6a3 3 0 0 1 3-3h5.379a2.25 2.25 0 0 1 1.59.659l2.122 2.121c.14.141.331.22.53.22H19.5a3 3 0 0 1 3 3v1.146A4.483 4.483 0 0 0 19.5 9h-15a4.483 4.483 0 0 0-3 1.146Z" />
                                                    </svg>
                                                ) : (
                                                    <svg
                                                        className="size-4 shrink-0 text-muted"
                                                        viewBox="0 0 24 24"
                                                        fill="none"
                                                        stroke="currentColor"
                                                        strokeWidth="1.75"
                                                        strokeLinecap="round"
                                                        strokeLinejoin="round"
                                                        aria-hidden="true"
                                                    >
                                                        <path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z" />
                                                        <path d="M14 2v4a2 2 0 0 0 2 2h4" />
                                                    </svg>
                                                )}
                                                <span className="truncate font-mono text-ink">{entry.name}</span>
                                            </span>

                                            <span className="shrink-0 font-mono text-xs text-muted">
                                                {isDir ? 'Directory' : formatBytes(entry.size)}
                                            </span>
                                        </Link>
                                    );
                                })}
                            </div>
                        </div>

                        {readme?.content && (
                            <section className="overflow-hidden rounded-xl bg-surface">
                                <div className="bg-subtle/45 px-5 py-3 text-xs font-semibold uppercase tracking-wider text-muted">
                                    {readme.name}
                                </div>
                                <div className="space-y-4 p-5 sm:p-6">
                                    {readme.truncated && (
                                        <p className="text-xs text-muted">README preview truncated.</p>
                                    )}
                                    <RepositoryMarkdown text={readme.content} resolveLink={readmeLink} />
                                </div>
                            </section>
                        )}
                    </>
                )}
            </div>
        </AppLayout>
    );
}
