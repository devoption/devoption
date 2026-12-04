import type { PermissionLabel, RoleSummary } from '../../components/admin/types';
import { AdminLayout } from '../../layouts/AdminLayout';

interface Props {
    roles: RoleSummary[];
    permissions: PermissionLabel[];
}

export default function AdminRoles({ roles, permissions }: Props) {
    return (
        <AdminLayout
            title="Roles & Permissions"
            description="Inspect RBAC roles and the capabilities granted to each role across DevOption."
            breadcrumbs={[{ label: 'Admin', href: '/admin' }, { label: 'Roles & Permissions' }]}
        >
            <div className="space-y-8">
                <section aria-label="Defined roles" className="grid gap-4 md:grid-cols-2">
                    {roles.map((role) => (
                        <div key={role.id} className="rounded-xl bg-surface p-6">
                            <div className="flex items-start justify-between gap-3">
                                <div>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <h2 className="text-base font-semibold text-ink">{role.name}</h2>
                                        <span className="rounded-full bg-subtle px-2.5 py-0.5 font-mono text-xs text-muted">
                                            {role.slug}
                                        </span>
                                        {role.isSystem && (
                                            <span className="rounded-full bg-brand-subtle px-2.5 py-0.5 text-[11px] font-medium text-brand">
                                                System role
                                            </span>
                                        )}
                                    </div>
                                    {role.description && (
                                        <p className="mt-2 text-sm leading-relaxed text-muted">{role.description}</p>
                                    )}
                                </div>

                                <span className="shrink-0 rounded-full bg-subtle px-3 py-1 text-xs font-medium text-ink">
                                    {role.usersCount} {role.usersCount === 1 ? 'user' : 'users'}
                                </span>
                            </div>

                            <div className="mt-5 flex flex-wrap gap-2">
                                {role.permissions.map((permission) => (
                                    <span
                                        key={permission.key}
                                        className="rounded-lg bg-canvas px-2.5 py-1 text-xs text-muted"
                                    >
                                        {permission.label}
                                    </span>
                                ))}
                            </div>
                        </div>
                    ))}
                </section>

                <section aria-label="Permissions matrix" className="overflow-hidden rounded-xl bg-surface">
                    <div className="px-6 py-5">
                        <h2 className="text-base font-semibold text-ink">Permissions matrix</h2>
                        <p className="mt-0.5 text-xs text-muted">
                            Overview of every defined permission and which roles grant it.
                        </p>
                    </div>

                    <div className="overflow-x-auto">
                        <table className="w-full text-left text-sm">
                            <thead className="bg-subtle/45">
                                <tr className="text-xs font-medium uppercase tracking-wider text-muted">
                                    <th className="px-6 py-3.5">Permission</th>
                                    <th className="px-4 py-3.5">Key</th>
                                    {roles.map((role) => (
                                        <th key={role.id} className="px-4 py-3.5 text-center">
                                            {role.name}
                                        </th>
                                    ))}
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-line">
                                {permissions.map((permission) => (
                                    <tr key={permission.key}>
                                        <td className="px-6 py-3.5 font-medium text-ink">{permission.label}</td>
                                        <td className="px-4 py-3.5 font-mono text-xs text-muted">{permission.key}</td>
                                        {roles.map((role) => {
                                            const granted =
                                                role.slug === 'admin' ||
                                                role.permissions.some((item) => item.key === permission.key);

                                            return (
                                                <td key={role.id} className="px-4 py-3.5 text-center">
                                                    {granted ? (
                                                        <span className="inline-flex items-center justify-center rounded-full bg-success-bg px-2.5 py-0.5 text-xs font-medium text-success-text">
                                                            Allowed
                                                        </span>
                                                    ) : (
                                                        <span className="text-xs text-muted/60">—</span>
                                                    )}
                                                </td>
                                            );
                                        })}
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                </section>
            </div>
        </AdminLayout>
    );
}
