import { Link } from '@inertiajs/react';
import { useState } from 'react';

import { Avatar } from '../../components/Avatar';
import { UserAccessEditor } from '../../components/admin/UserAccessEditor';
import { type AdminStats, type AdminUserRow, type RoleSummary, formatAdminDate } from '../../components/admin/types';
import { AdminLayout } from '../../layouts/AdminLayout';

interface Props {
    stats: AdminStats;
    pendingUsers: AdminUserRow[];
    recentUsers: AdminUserRow[];
    roles: RoleSummary[];
}

export default function AdminOverview({ stats, pendingUsers, recentUsers, roles }: Props) {
    const [editingUserId, setEditingUserId] = useState<number | null>(null);

    return (
        <AdminLayout
            title="Overview"
            description="Platform health, pending account approvals, and recent user activity."
            breadcrumbs={[{ label: 'Admin' }, { label: 'Overview' }]}
            actions={
                <Link
                    href="/admin/users"
                    className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                >
                    Manage users
                </Link>
            }
        >
            <div className="space-y-8">
                <section aria-label="Overview metrics" className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
                    <div className="rounded-xl bg-surface p-5">
                        <p className="text-xs font-medium uppercase tracking-wider text-muted">Total users</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-ink">{stats.totalUsers}</p>
                        <p className="mt-1 text-xs text-muted">{stats.adminUsers} administrator(s)</p>
                    </div>

                    <Link
                        href="/admin/users?status=pending"
                        className="group rounded-xl bg-surface p-5 transition hover:bg-surface/80"
                    >
                        <div className="flex items-center justify-between">
                            <p className="text-xs font-medium uppercase tracking-wider text-muted">Pending approval</p>
                            {stats.pendingUsers > 0 && (
                                <span className="rounded-full bg-warning-bg px-2 py-0.5 text-[11px] font-semibold text-warning-text">
                                    Needs review
                                </span>
                            )}
                        </div>
                        <p
                            className={`mt-2 text-3xl font-semibold tracking-tight ${
                                stats.pendingUsers > 0 ? 'text-warning-text' : 'text-ink'
                            }`}
                        >
                            {stats.pendingUsers}
                        </p>
                        <p className="mt-1 text-xs text-muted group-hover:text-brand">
                            {stats.pendingUsers > 0 ? 'Review approval queue →' : 'All caught up'}
                        </p>
                    </Link>

                    <div className="rounded-xl bg-surface p-5">
                        <p className="text-xs font-medium uppercase tracking-wider text-muted">Approved users</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-ink">{stats.approvedUsers}</p>
                        <p className="mt-1 text-xs text-muted">Active workspace accounts</p>
                    </div>

                    <Link
                        href="/admin/organizations"
                        className="group rounded-xl bg-surface p-5 transition hover:bg-surface/80"
                    >
                        <p className="text-xs font-medium uppercase tracking-wider text-muted">Organizations</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-ink">
                            {stats.totalOrganizations}
                        </p>
                        <p className="mt-1 text-xs text-muted group-hover:text-brand">Manage organizations →</p>
                    </Link>
                </section>

                <section className="rounded-xl bg-surface p-6">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <div>
                            <h2 className="text-base font-semibold text-ink">Pending approvals</h2>
                            <p className="mt-0.5 text-xs text-muted">
                                New registrations wait here without workspace access until approved and assigned a role.
                            </p>
                        </div>

                        {pendingUsers.length > 0 && (
                            <Link
                                href="/admin/users?status=pending"
                                className="text-xs font-medium text-brand transition hover:underline"
                            >
                                View all pending ({stats.pendingUsers})
                            </Link>
                        )}
                    </div>

                    {pendingUsers.length === 0 ? (
                        <div className="mt-5 rounded-xl bg-canvas/60 px-5 py-8 text-center">
                            <p className="text-sm font-medium text-ink">No accounts waiting for approval</p>
                            <p className="mt-1 text-xs text-muted">
                                New sign-ups will appear here automatically for review.
                            </p>
                        </div>
                    ) : (
                        <div className="mt-5 space-y-3">
                            {pendingUsers.map((user) => {
                                const isEditing = editingUserId === user.id;

                                return (
                                    <div key={user.id} className="rounded-xl bg-canvas/50 p-4">
                                        <div className="flex flex-wrap items-center justify-between gap-4">
                                            <div className="flex min-w-0 items-center gap-3">
                                                <Avatar
                                                    user={{
                                                        name: user.name,
                                                        initials: user.initials,
                                                        avatar_url: user.avatarUrl,
                                                    }}
                                                    size="md"
                                                />
                                                <div className="min-w-0">
                                                    <div className="flex flex-wrap items-center gap-2">
                                                        <p className="truncate text-sm font-semibold text-ink">
                                                            {user.name}
                                                        </p>
                                                        <span className="inline-flex items-center gap-1.5 rounded-full bg-warning-bg px-2.5 py-0.5 text-xs font-medium text-warning-text">
                                                            <span className="size-1.5 rounded-full bg-warning-text" />
                                                            Pending
                                                        </span>
                                                    </div>
                                                    <p className="mt-0.5 truncate text-xs text-muted">
                                                        {user.email} · Joined {formatAdminDate(user.createdAt)}
                                                    </p>
                                                </div>
                                            </div>

                                            <button
                                                type="button"
                                                onClick={() =>
                                                    setEditingUserId((current) =>
                                                        current === user.id ? null : user.id,
                                                    )
                                                }
                                                className="rounded-lg bg-brand px-3.5 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                                            >
                                                {isEditing ? 'Close' : 'Review & approve'}
                                            </button>
                                        </div>

                                        {isEditing && (
                                            <div className="mt-4">
                                                <UserAccessEditor
                                                    user={user}
                                                    roles={roles}
                                                    onClose={() => setEditingUserId(null)}
                                                />
                                            </div>
                                        )}
                                    </div>
                                );
                            })}
                        </div>
                    )}
                </section>

                <div className="grid gap-6 xl:grid-cols-3">
                    <section className="rounded-xl bg-surface p-6 xl:col-span-2">
                        <div className="flex items-center justify-between gap-3">
                            <div>
                                <h2 className="text-base font-semibold text-ink">Recent accounts</h2>
                                <p className="mt-0.5 text-xs text-muted">Latest users registered on the platform.</p>
                            </div>
                            <Link
                                href="/admin/users"
                                className="text-xs font-medium text-brand transition hover:underline"
                            >
                                View all users
                            </Link>
                        </div>

                        <div className="mt-4 overflow-x-auto">
                            <table className="w-full text-left text-sm">
                                <thead>
                                    <tr className="text-xs font-medium uppercase tracking-wider text-muted">
                                        <th className="py-2.5 pr-4">User</th>
                                        <th className="px-4 py-2.5">Status</th>
                                        <th className="px-4 py-2.5">Roles</th>
                                        <th className="py-2.5 pl-4 text-right">Joined</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-line">
                                    {recentUsers.map((user) => (
                                        <tr key={user.id}>
                                            <td className="py-3 pr-4">
                                                <div className="flex items-center gap-3">
                                                    <Avatar
                                                        user={{
                                                            name: user.name,
                                                            initials: user.initials,
                                                            avatar_url: user.avatarUrl,
                                                        }}
                                                        size="sm"
                                                    />
                                                    <div className="min-w-0">
                                                        <p className="truncate font-medium text-ink">{user.name}</p>
                                                        <p className="truncate text-xs text-muted">{user.email}</p>
                                                    </div>
                                                </div>
                                            </td>
                                            <td className="px-4 py-3">
                                                {user.approved ? (
                                                    <span className="inline-flex items-center gap-1.5 rounded-full bg-success-bg px-2.5 py-0.5 text-xs font-medium text-success-text">
                                                        Approved
                                                    </span>
                                                ) : (
                                                    <span className="inline-flex items-center gap-1.5 rounded-full bg-warning-bg px-2.5 py-0.5 text-xs font-medium text-warning-text">
                                                        Pending
                                                    </span>
                                                )}
                                            </td>
                                            <td className="px-4 py-3">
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
                                                        <span className="text-xs text-muted">None</span>
                                                    )}
                                                </div>
                                            </td>
                                            <td className="py-3 pl-4 text-right text-xs text-muted">
                                                {formatAdminDate(user.createdAt)}
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        </div>
                    </section>

                    <section className="rounded-xl bg-surface p-6">
                        <div className="flex items-center justify-between gap-3">
                            <div>
                                <h2 className="text-base font-semibold text-ink">Role distribution</h2>
                                <p className="mt-0.5 text-xs text-muted">Assigned accounts per role.</p>
                            </div>
                            <Link
                                href="/admin/roles"
                                className="text-xs font-medium text-brand transition hover:underline"
                            >
                                Details
                            </Link>
                        </div>

                        <div className="mt-5 space-y-3">
                            {roles.map((role) => (
                                <div key={role.id} className="rounded-xl bg-canvas/55 p-4">
                                    <div className="flex items-center justify-between gap-2">
                                        <div className="flex items-center gap-2">
                                            <span className="text-sm font-medium text-ink">{role.name}</span>
                                            <span className="rounded-full bg-subtle px-2 py-0.5 font-mono text-[11px] text-muted">
                                                {role.slug}
                                            </span>
                                        </div>
                                        <span className="text-sm font-semibold text-ink">{role.usersCount}</span>
                                    </div>
                                    {role.description && (
                                        <p className="mt-1.5 text-xs leading-relaxed text-muted">{role.description}</p>
                                    )}
                                </div>
                            ))}
                        </div>
                    </section>
                </div>
            </div>
        </AdminLayout>
    );
}
