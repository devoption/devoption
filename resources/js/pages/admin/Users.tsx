import { Link, router, useForm } from '@inertiajs/react';
import { type FormEvent, Fragment, useState } from 'react';

import { Avatar } from '../../components/Avatar';
import { UserAccessEditor } from '../../components/admin/UserAccessEditor';
import {
    type AdminStats,
    type AdminUserRow,
    type RoleSummary,
    type StatusFilter,
    formatAdminDate,
} from '../../components/admin/types';
import { AdminLayout } from '../../layouts/AdminLayout';

interface Props {
    stats: AdminStats;
    filters: {
        search: string;
        status: StatusFilter;
    };
    users: AdminUserRow[];
    roles: RoleSummary[];
    canImpersonate: boolean;
}

function filterParams(status: StatusFilter, search: string): Record<string, string> {
    const params: Record<string, string> = {};
    if (status !== 'all') params.status = status;
    if (search.trim()) params.search = search.trim();
    return params;
}

export default function AdminUsers({ stats, filters, users, roles, canImpersonate }: Props) {
    const [search, setSearch] = useState(filters.search);
    const [editingUserId, setEditingUserId] = useState<number | null>(null);
    const supportSession = useForm({});
    const supportQuery = new URLSearchParams(filterParams(filters.status, filters.search)).toString();

    function applyFilters(nextStatus: StatusFilter, nextSearch: string) {
        router.get('/admin/users', filterParams(nextStatus, nextSearch), {
            preserveState: true,
            preserveScroll: true,
            replace: true,
        });
    }

    function handleSearchSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        applyFilters(filters.status, search);
    }

    const statusTabs: { value: StatusFilter; label: string; count: number }[] = [
        { value: 'all', label: 'All users', count: stats.totalUsers },
        { value: 'pending', label: 'Pending approval', count: stats.pendingUsers },
        { value: 'approved', label: 'Approved', count: stats.approvedUsers },
    ];

    const pageTitle = filters.status === 'pending' ? 'Pending Approvals' : 'Users';
    const pageDescription =
        filters.status === 'pending'
            ? 'Review new accounts awaiting approval and assign their initial role.'
            : 'Create and manage platform accounts, approve new sign-ups, and update role assignments.';

    return (
        <AdminLayout
            title={pageTitle}
            description={pageDescription}
            breadcrumbs={[{ label: 'Admin', href: '/admin' }, { label: pageTitle }]}
            actions={
                <Link
                    href="/admin/users/new"
                    className="rounded-lg bg-brand px-4 py-2.5 text-sm font-semibold text-brand-foreground transition hover:bg-brand-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
                >
                    Create user
                </Link>
            }
        >
            <div className="space-y-6">
                <div className="flex flex-wrap items-center justify-between gap-4">
                    <div className="flex flex-wrap items-center gap-1.5 rounded-xl bg-subtle/70 p-1">
                        {statusTabs.map((tab) => {
                            const active = filters.status === tab.value;
                            return (
                                <button
                                    key={tab.value}
                                    type="button"
                                    onClick={() => applyFilters(tab.value, search)}
                                    className={`inline-flex items-center gap-2 rounded-lg px-3.5 py-2 text-sm font-medium transition ${
                                        active ? 'bg-surface text-ink shadow-xs' : 'text-muted hover:text-ink'
                                    }`}
                                >
                                    <span>{tab.label}</span>
                                    <span
                                        className={`rounded-full px-2 py-0.5 text-xs ${
                                            tab.value === 'pending' && tab.count > 0
                                                ? 'bg-warning-bg text-warning-text'
                                                : 'bg-subtle text-muted'
                                        }`}
                                    >
                                        {tab.count}
                                    </span>
                                </button>
                            );
                        })}
                    </div>

                    <form onSubmit={handleSearchSubmit} className="flex w-full max-w-md items-center gap-2">
                        <input
                            type="search"
                            value={search}
                            onChange={(event) => setSearch(event.target.value)}
                            placeholder="Search users by name or email..."
                            aria-label="Search users"
                            className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/70 focus:border-brand focus:ring-2 focus:ring-brand/25"
                        />
                        <button
                            type="submit"
                            className="shrink-0 rounded-lg bg-subtle px-4 py-3 text-sm font-medium text-ink transition hover:bg-ink/10"
                        >
                            Search
                        </button>
                        {(filters.search || filters.status !== 'all') && (
                            <button
                                type="button"
                                onClick={() => {
                                    setSearch('');
                                    applyFilters('all', '');
                                }}
                                className="shrink-0 rounded-lg px-3 py-3 text-sm text-muted transition hover:text-ink"
                            >
                                Reset
                            </button>
                        )}
                    </form>
                </div>

                <div className="overflow-hidden rounded-xl bg-surface">
                    {users.length === 0 ? (
                        <div className="px-6 py-14 text-center">
                            <p className="text-sm font-medium text-ink">No matching users found</p>
                            <p className="mt-1 text-xs text-muted">
                                {filters.status === 'pending'
                                    ? 'There are currently no accounts waiting for approval.'
                                    : 'Try clearing your search query or switching the status filter.'}
                            </p>
                        </div>
                    ) : (
                        <div className="overflow-x-auto">
                            <table className="w-full text-left text-sm">
                                <thead className="bg-subtle/45">
                                    <tr className="text-xs font-medium uppercase tracking-wider text-muted">
                                        <th className="px-6 py-3.5">User</th>
                                        <th className="px-4 py-3.5">Status</th>
                                        <th className="px-4 py-3.5">Roles</th>
                                        <th className="px-4 py-3.5">2FA</th>
                                        <th className="px-4 py-3.5">Joined</th>
                                        <th className="px-6 py-3.5 text-right">Actions</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-line">
                                    {users.map((user) => {
                                        const isEditing = editingUserId === user.id;

                                        return (
                                            <Fragment key={user.id}>
                                                <tr className="transition hover:bg-subtle/25">
                                                    <td className="px-6 py-4">
                                                        <div className="flex items-center gap-3">
                                                            <Avatar
                                                                user={{
                                                                    name: user.name,
                                                                    initials: user.initials,
                                                                    avatar_url: user.avatarUrl,
                                                                }}
                                                                size="md"
                                                            />
                                                            <div className="min-w-0">
                                                                <div className="flex items-center gap-2">
                                                                    <p className="truncate font-semibold text-ink">
                                                                        {user.name}
                                                                    </p>
                                                                    {user.isSelf && (
                                                                        <span className="rounded-full bg-subtle px-2 py-0.5 text-[11px] font-medium text-muted">
                                                                            You
                                                                        </span>
                                                                    )}
                                                                </div>
                                                                <p className="truncate text-xs text-muted">
                                                                    {user.email}
                                                                </p>
                                                            </div>
                                                        </div>
                                                    </td>

                                                    <td className="px-4 py-4">
                                                        {user.approved ? (
                                                            <span className="inline-flex items-center gap-1.5 rounded-full bg-success-bg px-2.5 py-0.5 text-xs font-medium text-success-text">
                                                                <span className="size-1.5 rounded-full bg-success-text" />
                                                                Approved
                                                            </span>
                                                        ) : (
                                                            <span className="inline-flex items-center gap-1.5 rounded-full bg-warning-bg px-2.5 py-0.5 text-xs font-medium text-warning-text">
                                                                <span className="size-1.5 rounded-full bg-warning-text" />
                                                                Pending
                                                            </span>
                                                        )}
                                                    </td>

                                                    <td className="px-4 py-4">
                                                        <div className="flex flex-wrap gap-1.5">
                                                            {user.roles.length > 0 ? (
                                                                user.roles.map((role) => (
                                                                    <span
                                                                        key={role.id}
                                                                        className={`rounded-full px-2.5 py-0.5 text-xs font-medium ${
                                                                            role.slug === 'admin'
                                                                                ? 'bg-brand-subtle text-brand'
                                                                                : 'bg-subtle text-ink'
                                                                        }`}
                                                                    >
                                                                        {role.name}
                                                                    </span>
                                                                ))
                                                            ) : (
                                                                <span className="text-xs text-muted">Unassigned</span>
                                                            )}
                                                        </div>
                                                    </td>

                                                    <td className="px-4 py-4">
                                                        {user.twoFactorEnabled ? (
                                                            <span className="rounded-full bg-success-bg px-2.5 py-0.5 text-xs font-medium text-success-text">
                                                                Enabled
                                                            </span>
                                                        ) : (
                                                            <span className="text-xs text-muted">Off</span>
                                                        )}
                                                    </td>

                                                    <td className="px-4 py-4 text-xs text-muted">
                                                        {formatAdminDate(user.createdAt)}
                                                    </td>

                                                    <td className="px-6 py-4 text-right">
                                                        <div className="flex flex-wrap items-center justify-end gap-2">
                                                            {canImpersonate && user.canBeImpersonated && (
                                                                <button
                                                                    type="button"
                                                                    disabled={supportSession.processing}
                                                                    aria-label={'View as ' + user.name}
                                                                    title="Start a read-only support session"
                                                                    onClick={() =>
                                                                        supportSession.post(
                                                                            '/admin/users/' +
                                                                                user.id +
                                                                                '/impersonate' +
                                                                                (supportQuery
                                                                                    ? '?' + supportQuery
                                                                                    : ''),
                                                                        )
                                                                    }
                                                                    className="rounded-lg px-3.5 py-2 text-xs font-medium text-brand transition hover:bg-brand-subtle focus-visible:outline-2 focus-visible:outline-brand disabled:opacity-50"
                                                                >
                                                                    View as user
                                                                </button>
                                                            )}
                                                            <button
                                                                type="button"
                                                                onClick={() =>
                                                                    setEditingUserId((current) =>
                                                                        current === user.id ? null : user.id,
                                                                    )
                                                                }
                                                                className={`rounded-lg px-3.5 py-2 text-xs font-medium transition ${
                                                                    !user.approved
                                                                        ? 'bg-brand text-brand-foreground hover:bg-brand-hover'
                                                                        : 'bg-subtle text-ink hover:bg-ink/10'
                                                                }`}
                                                            >
                                                                {isEditing
                                                                    ? 'Close'
                                                                    : user.approved
                                                                      ? 'Manage'
                                                                      : 'Review & approve'}
                                                            </button>
                                                        </div>
                                                    </td>
                                                </tr>

                                                {isEditing && (
                                                    <tr>
                                                        <td colSpan={6} className="px-6 pb-5 pt-2">
                                                            <UserAccessEditor
                                                                user={user}
                                                                roles={roles}
                                                                onClose={() => setEditingUserId(null)}
                                                            />
                                                        </td>
                                                    </tr>
                                                )}
                                            </Fragment>
                                        );
                                    })}
                                </tbody>
                            </table>
                        </div>
                    )}
                </div>
            </div>
        </AdminLayout>
    );
}
