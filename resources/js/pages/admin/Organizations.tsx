import { Link, router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { formatAdminDate } from '../../components/admin/types';
import { AdminLayout } from '../../layouts/AdminLayout';

interface AdminOrganizationRow {
    id: number;
    parentId: number | null;
    name: string;
    slug: string;
    fullPath: string;
    initials: string;
    description: string | null;
    membersCount: number;
    childrenCount: number;
    owners: string[];
    createdAt: string;
}

interface Props {
    organizations: AdminOrganizationRow[];
    filters: {
        search: string;
    };
}

export default function AdminOrganizations({ organizations, filters }: Props) {
    const [search, setSearch] = useState(filters.search);

    function submitSearch(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        const params: Record<string, string> = {};
        if (search.trim() !== '') {
            params.search = search.trim();
        }

        router.get('/admin/organizations', params, {
            preserveState: true,
            preserveScroll: true,
            replace: true,
        });
    }

    return (
        <AdminLayout
            title="Organizations"
            description="View and manage all organizations and nested sub-organizations across DevOption."
            breadcrumbs={[{ label: 'Admin', href: '/admin' }, { label: 'Organizations' }]}
            actions={
                <Link
                    href="/organizations/new"
                    className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                >
                    New organization
                </Link>
            }
        >
            <div className="space-y-6">
                <form onSubmit={submitSearch} className="flex w-full max-w-md items-center gap-2">
                    <input
                        type="search"
                        value={search}
                        onChange={(event) => setSearch(event.target.value)}
                        placeholder="Search organizations by name or path..."
                        aria-label="Search organizations"
                        className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/70 focus:border-brand focus:ring-2 focus:ring-brand/25"
                    />
                    <button
                        type="submit"
                        className="shrink-0 rounded-lg bg-subtle px-4 py-3 text-sm font-medium text-ink transition hover:bg-ink/10"
                    >
                        Search
                    </button>
                    {filters.search && (
                        <button
                            type="button"
                            onClick={() => {
                                setSearch('');
                                router.get('/admin/organizations', {}, { preserveState: true, replace: true });
                            }}
                            className="shrink-0 rounded-lg px-3 py-3 text-sm text-muted transition hover:text-ink"
                        >
                            Reset
                        </button>
                    )}
                </form>

                <div className="overflow-hidden rounded-xl bg-surface">
                    {organizations.length === 0 ? (
                        <div className="px-6 py-14 text-center">
                            <p className="text-sm font-medium text-ink">No organizations found</p>
                            <p className="mt-1 text-xs text-muted">
                                {filters.search
                                    ? 'Try clearing your search query.'
                                    : 'Create the first organization to get started.'}
                            </p>
                        </div>
                    ) : (
                        <div className="overflow-x-auto">
                            <table className="w-full text-left text-sm">
                                <thead className="bg-subtle/45">
                                    <tr className="text-xs font-medium uppercase tracking-wider text-muted">
                                        <th className="px-6 py-3.5">Organization</th>
                                        <th className="px-4 py-3.5">Direct owners</th>
                                        <th className="px-4 py-3.5">Members</th>
                                        <th className="px-4 py-3.5">Sub-orgs</th>
                                        <th className="px-4 py-3.5">Created</th>
                                        <th className="px-6 py-3.5 text-right">Actions</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-line">
                                    {organizations.map((org) => (
                                        <tr key={org.id} className="transition hover:bg-subtle/25">
                                            <td className="px-6 py-4">
                                                <div className="flex items-center gap-3">
                                                    <div className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-brand-subtle text-xs font-semibold text-brand">
                                                        {org.initials}
                                                    </div>
                                                    <div className="min-w-0">
                                                        <div className="flex items-center gap-2">
                                                            <p className="truncate font-semibold text-ink">
                                                                {org.name}
                                                            </p>
                                                            {org.parentId !== null && (
                                                                <span className="rounded-md bg-subtle px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide text-muted">
                                                                    Sub-org
                                                                </span>
                                                            )}
                                                        </div>
                                                        <p className="truncate font-mono text-xs text-muted">
                                                            /{org.fullPath}
                                                        </p>
                                                    </div>
                                                </div>
                                            </td>
                                            <td className="px-4 py-4 text-xs text-muted">
                                                {org.owners.length > 0
                                                    ? org.owners.join(', ')
                                                    : 'Inherited / unassigned'}
                                            </td>
                                            <td className="px-4 py-4 text-xs font-medium text-ink">
                                                {org.membersCount}
                                            </td>
                                            <td className="px-4 py-4 text-xs text-muted">{org.childrenCount}</td>
                                            <td className="px-4 py-4 text-xs text-muted">
                                                {formatAdminDate(org.createdAt)}
                                            </td>
                                            <td className="px-6 py-4 text-right">
                                                <div className="inline-flex items-center gap-2">
                                                    <Link
                                                        href={`/${org.fullPath}`}
                                                        className="rounded-lg bg-subtle px-3 py-1.5 text-xs font-medium text-ink transition hover:bg-ink/10"
                                                    >
                                                        View
                                                    </Link>
                                                    <Link
                                                        href={`/${org.fullPath}/-/settings`}
                                                        className="rounded-lg bg-brand-subtle px-3 py-1.5 text-xs font-medium text-brand transition hover:bg-brand hover:text-brand-foreground"
                                                    >
                                                        Manage
                                                    </Link>
                                                </div>
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        </div>
                    )}
                </div>
            </div>
        </AdminLayout>
    );
}
