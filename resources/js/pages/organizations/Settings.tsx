import { Link, router, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AppSelect, type SelectOption } from '../../components/AppSelect';
import { Avatar } from '../../components/Avatar';
import { formatAdminDate } from '../../components/admin/types';
import { AppLayout, type BreadcrumbItem } from '../../layouts/AppLayout';

type OrganizationRole = 'owner' | 'admin' | 'member';

interface AncestorSummary {
    id: number;
    name: string;
    slug: string;
    fullPath: string;
}

interface OrganizationDetail {
    id: number;
    parentId: number | null;
    parentFullPath: string | null;
    name: string;
    slug: string;
    fullPath: string;
    initials: string;
    description: string | null;
    createdAt: string;
    membersCount: number;
    ownersCount: number;
    childrenCount: number;
    descendantsCount: number;
    currentRole: OrganizationRole | null;
    currentRoleLabel: string | null;
    isMember: boolean;
    isInheritedRole: boolean;
    isSupportView: boolean;
    canManage: boolean;
    canCreateChild: boolean;
    canAssignOwner: boolean;
    canDelete: boolean;
    ancestors: AncestorSummary[];
}

interface OrganizationMemberRow {
    id: number;
    name: string;
    initials: string;
    email: string;
    avatarUrl: string | null;
    role: OrganizationRole;
    roleLabel: string;
    isSelf: boolean;
    isInherited: boolean;
    inheritedFrom: string | null;
    joinedAt: string;
}

interface Props {
    organization: OrganizationDetail;
    members: OrganizationMemberRow[];
}

export default function OrganizationSettings({ organization, members }: Props) {
    const [confirmingDelete, setConfirmingDelete] = useState(false);
    const [memberActionError, setMemberActionError] = useState<string | null>(null);

    const detailsForm = useForm({
        name: organization.name,
        slug: organization.slug,
        description: organization.description ?? '',
    });

    const addMemberForm = useForm<{ email: string; role: OrganizationRole }>({
        email: '',
        role: 'member',
    });

    const deleteForm = useForm({
        confirmation: '',
    });

    const settingsBase = `/${organization.fullPath}/-/settings`;
    const membersBase = `/${organization.fullPath}/-/members`;
    const pathPrefix = organization.parentFullPath ? `/${organization.parentFullPath}/` : '/';
    const roleOptions: SelectOption<OrganizationRole>[] = [
        { value: 'member', label: 'Member' },
        { value: 'admin', label: 'Admin' },
    ];
    if (organization.canAssignOwner) roleOptions.push({ value: 'owner', label: 'Owner' });

    function submitDetails(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        detailsForm.patch(settingsBase, {
            preserveScroll: true,
        });
    }

    function submitAddMember(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        setMemberActionError(null);
        addMemberForm.post(membersBase, {
            preserveScroll: true,
            onSuccess: () => addMemberForm.reset('email'),
        });
    }

    function updateMemberRole(member: OrganizationMemberRow, nextRole: OrganizationRole) {
        setMemberActionError(null);
        router.patch(
            `${membersBase}/${member.id}`,
            { role: nextRole },
            {
                preserveScroll: true,
                onError: (errors) => {
                    setMemberActionError(errors.role ?? 'Unable to update member role.');
                },
            },
        );
    }

    function removeMember(member: OrganizationMemberRow) {
        setMemberActionError(null);
        router.delete(`${membersBase}/${member.id}`, {
            preserveScroll: true,
            onError: (errors) => {
                setMemberActionError(errors.member ?? 'Unable to remove member.');
            },
        });
    }

    function submitDelete(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        deleteForm.delete(settingsBase);
    }

    const breadcrumbs: BreadcrumbItem[] = [
        { label: 'Dashboard', href: '/dashboard' },
        ...organization.ancestors.map((ancestor) => ({
            label: ancestor.name,
            href: `/${ancestor.fullPath}`,
        })),
        { label: organization.name, href: `/${organization.fullPath}` },
        { label: 'Settings' },
    ];

    return (
        <AppLayout
            title="Organization Settings"
            description={`Manage namespace details, team membership, and access for /${organization.fullPath}.`}
            breadcrumbs={breadcrumbs}
            actions={
                <Link
                    href={`/${organization.fullPath}`}
                    className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                >
                    Back to overview
                </Link>
            }
        >
            <div className="space-y-12">
                {organization.isSupportView && (
                    <div className="rounded-xl bg-warning-bg px-4 py-3 text-sm text-warning-text">
                        Managing <span className="font-semibold">{organization.name}</span> with platform{' '}
                        <span className="font-semibold">Support access</span> — you are not a direct member of this
                        organization.
                    </div>
                )}

                <section className="grid gap-6 md:grid-cols-3">
                    <div>
                        <h2 className="text-base font-medium text-ink">General information</h2>
                        <p className="mt-1 text-sm text-muted">
                            Update the display name, namespace slug, and description. Changing the slug automatically
                            updates paths for any nested sub-organizations.
                        </p>
                    </div>

                    <div className="rounded-xl bg-surface p-6 md:col-span-2">
                        <form onSubmit={submitDetails} className="space-y-5">
                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="name" className="text-sm font-medium text-ink">
                                    Organization name
                                </label>
                                <input
                                    id="name"
                                    type="text"
                                    name="name"
                                    required
                                    value={detailsForm.data.name}
                                    onChange={(event) => detailsForm.setData('name', event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {detailsForm.errors.name && (
                                    <p className="text-xs text-danger">{detailsForm.errors.name}</p>
                                )}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="slug" className="text-sm font-medium text-ink">
                                    Namespace path
                                </label>
                                <div className="flex items-center rounded-lg bg-input focus-within:ring-2 focus-within:ring-brand/25">
                                    <span className="pl-4 font-mono text-sm text-muted select-none">{pathPrefix}</span>
                                    <input
                                        id="slug"
                                        type="text"
                                        name="slug"
                                        required
                                        value={detailsForm.data.slug}
                                        onChange={(event) => detailsForm.setData('slug', event.target.value)}
                                        className="w-full rounded-r-lg border border-transparent bg-transparent py-3 pr-4 pl-0.5 font-mono text-base text-ink outline-none"
                                    />
                                </div>
                                {detailsForm.errors.slug && (
                                    <p className="text-xs text-danger">{detailsForm.errors.slug}</p>
                                )}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="description" className="text-sm font-medium text-ink">
                                    Description
                                </label>
                                <textarea
                                    id="description"
                                    name="description"
                                    rows={3}
                                    value={detailsForm.data.description}
                                    onChange={(event) => detailsForm.setData('description', event.target.value)}
                                    placeholder="Briefly describe this organization."
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {detailsForm.errors.description && (
                                    <p className="text-xs text-danger">{detailsForm.errors.description}</p>
                                )}
                            </div>

                            <div>
                                <button
                                    type="submit"
                                    disabled={detailsForm.processing}
                                    className="rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground outline-none transition hover:bg-brand-hover focus-visible:ring-2 focus-visible:ring-brand disabled:opacity-50"
                                >
                                    {detailsForm.processing ? 'Saving...' : 'Save changes'}
                                </button>
                            </div>
                        </form>
                    </div>
                </section>

                <section id="members" className="grid gap-6 md:grid-cols-3">
                    <div>
                        <h2 className="text-base font-medium text-ink">Members & roles</h2>
                        <p className="mt-1 text-sm text-muted">
                            Add approved DevOption users directly to {organization.name}. Members added here also
                            inherit access to any sub-organizations beneath /{organization.fullPath}.
                        </p>
                    </div>

                    <div className="space-y-4 md:col-span-2">
                        <div className="rounded-xl bg-surface p-6">
                            <h3 className="text-sm font-semibold text-ink">Add a member</h3>
                            <p className="mt-0.5 text-xs text-muted">
                                Enter the email address of an approved DevOption account.
                            </p>

                            <form onSubmit={submitAddMember} className="mt-4 flex flex-col gap-3 sm:flex-row">
                                <input
                                    type="email"
                                    name="email"
                                    required
                                    placeholder="teammate@example.com"
                                    aria-label="Member email"
                                    value={addMemberForm.data.email}
                                    onChange={(event) => addMemberForm.setData('email', event.target.value)}
                                    className="min-w-0 flex-1 rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />

                                <AppSelect
                                    name="role"
                                    aria-label="Member role"
                                    value={addMemberForm.data.role}
                                    options={roleOptions}
                                    onValueChange={(role) => addMemberForm.setData('role', role)}
                                />

                                <button
                                    type="submit"
                                    disabled={addMemberForm.processing}
                                    className="shrink-0 rounded-lg bg-brand px-4 py-3 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover disabled:opacity-50"
                                >
                                    {addMemberForm.processing ? 'Adding...' : 'Add member'}
                                </button>
                            </form>

                            {addMemberForm.errors.email && (
                                <p className="mt-2 text-xs text-danger">{addMemberForm.errors.email}</p>
                            )}
                            {addMemberForm.errors.role && (
                                <p className="mt-2 text-xs text-danger">{addMemberForm.errors.role}</p>
                            )}
                        </div>

                        <div className="rounded-xl bg-surface p-6">
                            <div className="flex items-center justify-between">
                                <h3 className="text-sm font-semibold text-ink">
                                    Members ({organization.membersCount})
                                </h3>
                            </div>

                            {memberActionError && <p className="mt-2 text-xs text-danger">{memberActionError}</p>}

                            {members.length === 0 ? (
                                <p className="mt-3 text-xs text-muted">No members assigned to this organization yet.</p>
                            ) : (
                                <div className="mt-4 divide-y divide-line">
                                    {members.map((member) => {
                                        const isLastRootOwner =
                                            organization.parentId === null &&
                                            !member.isInherited &&
                                            member.role === 'owner' &&
                                            organization.ownersCount <= 1;
                                        const canChangeRole =
                                            !member.isInherited &&
                                            !isLastRootOwner &&
                                            (organization.canAssignOwner || member.role !== 'owner');
                                        const canRemove =
                                            !member.isInherited &&
                                            !isLastRootOwner &&
                                            (member.isSelf || organization.canAssignOwner || member.role !== 'owner');

                                        return (
                                            <div
                                                key={member.id}
                                                className="flex flex-wrap items-center justify-between gap-4 py-3.5 first:pt-0 last:pb-0"
                                            >
                                                <div className="flex min-w-0 items-center gap-3">
                                                    <Avatar
                                                        user={{
                                                            name: member.name,
                                                            initials: member.initials,
                                                            avatar_url: member.avatarUrl,
                                                        }}
                                                        size="md"
                                                    />
                                                    <div className="min-w-0">
                                                        <div className="flex flex-wrap items-center gap-2">
                                                            <p className="truncate text-sm font-medium text-ink">
                                                                {member.name}
                                                            </p>
                                                            {member.isSelf && (
                                                                <span className="rounded-full bg-subtle px-2 py-0.5 text-[11px] text-muted">
                                                                    You
                                                                </span>
                                                            )}
                                                            {member.isInherited && member.inheritedFrom && (
                                                                <span className="rounded-full bg-subtle px-2 py-0.5 text-[11px] text-muted">
                                                                    Inherited from {member.inheritedFrom}
                                                                </span>
                                                            )}
                                                        </div>
                                                        <p className="truncate text-xs text-muted">
                                                            {member.email} · Joined {formatAdminDate(member.joinedAt)}
                                                        </p>
                                                    </div>
                                                </div>

                                                <div className="flex items-center gap-2.5">
                                                    {canChangeRole ? (
                                                        <AppSelect
                                                            aria-label={`Role for ${member.name}`}
                                                            value={member.role}
                                                            options={roleOptions}
                                                            onValueChange={(role) => updateMemberRole(member, role)}
                                                            size="compact"
                                                        />
                                                    ) : (
                                                        <span className="rounded-full bg-brand-subtle px-2.5 py-1 text-xs font-medium text-brand">
                                                            {member.roleLabel}
                                                        </span>
                                                    )}

                                                    {canRemove && (
                                                        <button
                                                            type="button"
                                                            onClick={() => removeMember(member)}
                                                            className="rounded-lg bg-danger/12 px-3 py-2 text-xs font-medium text-danger transition hover:bg-danger/20"
                                                        >
                                                            {member.isSelf ? 'Leave' : 'Remove'}
                                                        </button>
                                                    )}
                                                </div>
                                            </div>
                                        );
                                    })}
                                </div>
                            )}
                        </div>
                    </div>
                </section>

                {organization.canDelete && (
                    <section className="grid gap-6 md:grid-cols-3">
                        <div>
                            <h2 className="text-base font-medium text-danger">Delete organization</h2>
                            <p className="mt-1 text-sm text-muted">
                                Permanently remove {organization.name}
                                {organization.descendantsCount > 0
                                    ? ` and its ${organization.descendantsCount} nested sub-organization(s)`
                                    : ''}
                                . This action cannot be undone.
                            </p>
                        </div>

                        <div className="rounded-xl bg-surface p-6 md:col-span-2">
                            {confirmingDelete ? (
                                <form onSubmit={submitDelete} className="space-y-4">
                                    <p className="text-sm text-muted">
                                        Type{' '}
                                        <span className="font-mono font-semibold text-ink">
                                            {organization.fullPath}
                                        </span>{' '}
                                        to confirm deleting{' '}
                                        <span className="font-medium text-ink">{organization.name}</span>
                                        {organization.descendantsCount > 0 && (
                                            <>
                                                {' '}
                                                along with{' '}
                                                <span className="font-medium text-danger">
                                                    {organization.descendantsCount} sub-organization(s)
                                                </span>
                                            </>
                                        )}
                                        .
                                    </p>

                                    <div className="flex flex-col gap-1.5">
                                        <label htmlFor="delete_confirmation" className="text-sm font-medium text-ink">
                                            Organization path
                                        </label>
                                        <input
                                            id="delete_confirmation"
                                            type="text"
                                            name="confirmation"
                                            required
                                            autoFocus
                                            placeholder={organization.fullPath}
                                            value={deleteForm.data.confirmation}
                                            onChange={(event) => deleteForm.setData('confirmation', event.target.value)}
                                            className="w-full rounded-lg border border-transparent bg-input px-4 py-3 font-mono text-base text-ink outline-none transition focus:border-danger focus:ring-2 focus:ring-danger/25"
                                        />
                                        {deleteForm.errors.confirmation && (
                                            <p className="text-xs text-danger">{deleteForm.errors.confirmation}</p>
                                        )}
                                    </div>

                                    <div className="flex items-center gap-2.5">
                                        <button
                                            type="submit"
                                            disabled={deleteForm.processing}
                                            className="rounded-lg bg-danger px-4 py-2.5 text-sm font-medium text-white transition hover:opacity-90 disabled:opacity-50"
                                        >
                                            {deleteForm.processing ? 'Deleting...' : 'Permanently delete'}
                                        </button>

                                        <button
                                            type="button"
                                            onClick={() => {
                                                setConfirmingDelete(false);
                                                deleteForm.reset();
                                                deleteForm.clearErrors();
                                            }}
                                            className="rounded-lg bg-subtle px-4 py-2.5 text-sm font-medium text-ink transition hover:bg-ink/10"
                                        >
                                            Cancel
                                        </button>
                                    </div>
                                </form>
                            ) : (
                                <button
                                    type="button"
                                    onClick={() => setConfirmingDelete(true)}
                                    className="rounded-lg bg-danger/12 px-4 py-2.5 text-sm font-medium text-danger transition hover:bg-danger/20"
                                >
                                    Delete organization
                                </button>
                            )}
                        </div>
                    </section>
                )}
            </div>
        </AppLayout>
    );
}
