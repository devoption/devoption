import { router, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import type { AdminUserRow, RoleSummary } from './types';

interface Props {
    user: AdminUserRow;
    roles: RoleSummary[];
    onClose: () => void;
}

export function UserAccessEditor({ user, roles, onClose }: Props) {
    const defaultMemberRole = roles.find((role) => role.slug === 'member');
    const initialRoleIds =
        user.roles.length > 0 ? user.roles.map((role) => role.id) : defaultMemberRole ? [defaultMemberRole.id] : [];

    const [confirmingDelete, setConfirmingDelete] = useState(false);

    const form = useForm<{ approved: boolean; role_ids: number[] }>({
        approved: true,
        role_ids: initialRoleIds,
    });

    function toggleRole(roleId: number) {
        const current = form.data.role_ids;
        const next = current.includes(roleId) ? current.filter((id) => id !== roleId) : [...current, roleId];
        form.setData('role_ids', next);
    }

    function submitApproval(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.transform((data) => ({
            ...data,
            approved: true,
        }));
        form.patch(`/admin/users/${user.id}`, {
            preserveScroll: true,
            onSuccess: () => onClose(),
        });
    }

    function revokeAccess() {
        form.transform(() => ({
            approved: false,
            role_ids: [],
        }));
        form.patch(`/admin/users/${user.id}`, {
            preserveScroll: true,
            onSuccess: () => onClose(),
        });
    }

    function deleteUser() {
        router.delete(`/admin/users/${user.id}`, {
            preserveScroll: true,
            onSuccess: () => onClose(),
        });
    }

    return (
        <div className="rounded-xl bg-canvas/75 p-5">
            <form onSubmit={submitApproval} className="space-y-4">
                <div>
                    <p className="text-sm font-medium text-ink">
                        {user.approved ? `Manage roles for ${user.name}` : `Approve ${user.name} & assign roles`}
                    </p>
                    <p className="mt-0.5 text-xs text-muted">
                        {user.approved
                            ? 'Select the roles that determine what this account can access.'
                            : 'Select at least one role to approve this account and unlock workspace access.'}
                    </p>
                </div>

                <div className="grid gap-3 md:grid-cols-2">
                    {roles.map((role) => {
                        const checked = form.data.role_ids.includes(role.id);
                        const lockedSelfAdmin = user.isSelf && role.slug === 'admin';

                        return (
                            <label
                                key={role.id}
                                className={`flex cursor-pointer items-start gap-3 rounded-xl p-4 transition ${
                                    checked ? 'bg-brand-subtle/75' : 'bg-surface hover:bg-surface/80'
                                } ${lockedSelfAdmin ? 'cursor-not-allowed opacity-80' : ''}`}
                            >
                                <input
                                    type="checkbox"
                                    checked={checked}
                                    disabled={lockedSelfAdmin}
                                    onChange={() => toggleRole(role.id)}
                                    className="mt-0.5 size-4 rounded accent-brand"
                                />
                                <div className="min-w-0 flex-1">
                                    <div className="flex items-center gap-2">
                                        <span className="text-sm font-medium text-ink">{role.name}</span>
                                        <span className="rounded-full bg-subtle px-2 py-0.5 font-mono text-[11px] text-muted">
                                            {role.slug}
                                        </span>
                                        {lockedSelfAdmin && <span className="text-[11px] text-muted">(required)</span>}
                                    </div>
                                    {role.description && (
                                        <p className="mt-1 text-xs leading-relaxed text-muted">{role.description}</p>
                                    )}
                                </div>
                            </label>
                        );
                    })}
                </div>

                {form.errors.role_ids && <p className="text-xs text-danger">{form.errors.role_ids}</p>}
                {form.errors.approved && <p className="text-xs text-danger">{form.errors.approved}</p>}

                <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
                    <div className="flex flex-wrap items-center gap-2.5">
                        <button
                            type="submit"
                            disabled={form.processing}
                            className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground outline-none transition hover:bg-brand-hover focus-visible:ring-2 focus-visible:ring-brand disabled:opacity-50"
                        >
                            {form.processing ? 'Saving...' : user.approved ? 'Save roles' : 'Approve & assign roles'}
                        </button>

                        {user.approved && !user.isSelf && (
                            <button
                                type="button"
                                disabled={form.processing}
                                onClick={revokeAccess}
                                className="rounded-lg bg-warning-bg px-4 py-2 text-sm font-medium text-warning-text transition hover:opacity-90 disabled:opacity-50"
                            >
                                Revoke access
                            </button>
                        )}

                        <button
                            type="button"
                            onClick={onClose}
                            className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                        >
                            Cancel
                        </button>
                    </div>

                    {!user.isSelf && (
                        <div>
                            {confirmingDelete ? (
                                <div className="flex items-center gap-2">
                                    <span className="text-xs text-danger">Permanently remove {user.firstName}?</span>
                                    <button
                                        type="button"
                                        onClick={deleteUser}
                                        className="rounded-lg bg-danger px-3 py-1.5 text-xs font-medium text-white transition hover:opacity-90"
                                    >
                                        Confirm remove
                                    </button>
                                    <button
                                        type="button"
                                        onClick={() => setConfirmingDelete(false)}
                                        className="rounded-lg bg-subtle px-3 py-1.5 text-xs font-medium text-ink transition hover:bg-ink/10"
                                    >
                                        Keep
                                    </button>
                                </div>
                            ) : (
                                <button
                                    type="button"
                                    onClick={() => setConfirmingDelete(true)}
                                    className="rounded-lg bg-danger/12 px-3.5 py-2 text-xs font-medium text-danger transition hover:bg-danger/20"
                                >
                                    {user.approved ? 'Remove user' : 'Reject & remove'}
                                </button>
                            )}
                        </div>
                    )}
                </div>
            </form>
        </div>
    );
}
