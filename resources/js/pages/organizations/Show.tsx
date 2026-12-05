import { Link } from '@inertiajs/react';

import { Avatar } from '../../components/Avatar';
import { formatAdminDate } from '../../components/admin/types';
import { AppLayout, type BreadcrumbItem } from '../../layouts/AppLayout';

interface AncestorSummary {
    id: number;
    name: string;
    slug: string;
    fullPath: string;
}

interface ChildOrganizationRow {
    id: number;
    name: string;
    slug: string;
    fullPath: string;
    initials: string;
    description: string | null;
    membersCount: number;
    childrenCount: number;
    createdAt: string;
}

interface OrgProjectRepoChip {
    id: number;
    name: string;
    fullPath: string;
    kind: 'laravel_rust_app' | 'laravel_rust_library';
    kindShortLabel: string;
}

interface OrgProjectRow {
    id: number;
    name: string;
    slug: string;
    url: string;
    description: string | null;
    repositoriesCount: number;
    repositories: OrgProjectRepoChip[];
    createdAt: string;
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
    projectsCount: number;
    childrenCount: number;
    descendantsCount: number;
    currentRole: 'owner' | 'admin' | 'member' | null;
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
    role: 'owner' | 'admin' | 'member';
    roleLabel: string;
    isSelf: boolean;
    isInherited: boolean;
    inheritedFrom: string | null;
    joinedAt: string;
}

interface Props {
    organization: OrganizationDetail;
    members: OrganizationMemberRow[];
    children: ChildOrganizationRow[];
    projects: OrgProjectRow[];
}

export default function OrganizationShow({ organization, members, children, projects }: Props) {
    const breadcrumbs: BreadcrumbItem[] = [
        { label: 'Dashboard', href: '/dashboard' },
        ...organization.ancestors.map((ancestor) => ({
            label: ancestor.name,
            href: `/${ancestor.fullPath}`,
        })),
        { label: organization.name },
    ];

    return (
        <AppLayout
            title={organization.name}
            description={organization.description ?? `Namespace · /${organization.fullPath}`}
            breadcrumbs={breadcrumbs}
            actions={
                <>
                    <Link
                        href={`/ideas?organization=${organization.id}`}
                        className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                    >
                        Ideas
                    </Link>
                    {organization.canManage ? (
                        <>
                            <Link
                                href={`/${organization.fullPath}/-/projects/new`}
                                className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                            >
                                New project
                            </Link>
                            {organization.canCreateChild && (
                                <Link
                                    href={`/${organization.fullPath}/-/new`}
                                    className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                                >
                                    New sub-org
                                </Link>
                            )}
                            <Link
                                href={`/${organization.fullPath}/-/settings`}
                                className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                            >
                                Settings
                            </Link>
                        </>
                    ) : undefined}
                </>
            }
        >
            <div className="space-y-8">
                {organization.isSupportView && (
                    <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl bg-warning-bg px-4 py-3 text-sm text-warning-text">
                        <span>
                            Viewing <span className="font-semibold">{organization.name}</span> with platform{' '}
                            <span className="font-semibold">Support access</span> — you are not a direct member of this
                            organization.
                        </span>
                    </div>
                )}

                <section aria-label="Organization summary" className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                    <div className="rounded-xl bg-surface p-5">
                        <p className="text-xs font-medium uppercase tracking-wider text-muted">Projects</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-ink">
                            {organization.projectsCount}
                        </p>
                        <p className="mt-1 text-xs text-muted">Multi-repo workspaces</p>
                    </div>

                    <div className="rounded-xl bg-surface p-5">
                        <p className="text-xs font-medium uppercase tracking-wider text-muted">Sub-organizations</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-ink">
                            {organization.childrenCount}
                        </p>
                        <p className="mt-1 text-xs text-muted">
                            {organization.descendantsCount} total nested namespace(s)
                        </p>
                    </div>

                    <div className="rounded-xl bg-surface p-5">
                        <p className="text-xs font-medium uppercase tracking-wider text-muted">Members</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-ink">
                            {organization.membersCount}
                        </p>
                        <p className="mt-1 text-xs text-muted">{organization.ownersCount} direct owner(s)</p>
                    </div>

                    <div className="rounded-xl bg-surface p-5">
                        <p className="text-xs font-medium uppercase tracking-wider text-muted">Your access</p>
                        <p className="mt-2 text-3xl font-semibold tracking-tight text-ink">
                            {organization.currentRoleLabel ?? 'Support access'}
                        </p>
                        <p className="mt-1 text-xs text-muted">
                            {organization.isSupportView
                                ? 'Platform admin support oversight'
                                : organization.isInheritedRole
                                  ? 'Inherited from parent organization'
                                  : organization.canManage
                                    ? 'Can manage projects & sub-orgs'
                                    : 'Standard member access'}
                        </p>
                    </div>
                </section>

                <section aria-label="Projects" className="rounded-xl bg-surface p-6">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <div>
                            <h2 className="text-base font-semibold text-ink">Projects</h2>
                            <p className="mt-0.5 text-xs text-muted">
                                Group one or more Laravel Rust apps and Cargo libraries under /{organization.fullPath}.
                            </p>
                        </div>

                        {organization.canManage && (
                            <Link
                                href={`/${organization.fullPath}/-/projects/new`}
                                className="rounded-lg bg-brand-subtle px-3.5 py-2 text-xs font-medium text-brand transition hover:bg-brand hover:text-brand-foreground"
                            >
                                New project
                            </Link>
                        )}
                    </div>

                    {projects.length === 0 ? (
                        <div className="mt-4 rounded-xl bg-canvas/55 px-5 py-8 text-center">
                            <p className="text-sm font-medium text-ink">No projects yet</p>
                            <p className="mt-1 text-xs text-muted">
                                {organization.canManage
                                    ? 'Create a project to host Laravel Rust applications and shared Cargo libraries.'
                                    : 'Projects created in this organization will appear here.'}
                            </p>
                        </div>
                    ) : (
                        <div className="mt-4 grid gap-4 md:grid-cols-2">
                            {projects.map((project) => (
                                <div
                                    key={project.id}
                                    className="flex flex-col justify-between rounded-xl bg-canvas/55 p-5 transition hover:bg-canvas/80"
                                >
                                    <div>
                                        <div className="flex items-start justify-between gap-3">
                                            <Link href={project.url} className="group min-w-0">
                                                <h3 className="truncate text-base font-semibold text-ink transition group-hover:text-brand">
                                                    {project.name}
                                                </h3>
                                                <p className="mt-0.5 text-xs text-muted">
                                                    {project.repositoriesCount}{' '}
                                                    {project.repositoriesCount === 1 ? 'repository' : 'repositories'}
                                                </p>
                                            </Link>

                                            <Link
                                                href={project.url}
                                                className="shrink-0 rounded-lg bg-brand-subtle px-3 py-1.5 text-xs font-medium text-brand transition hover:bg-brand hover:text-brand-foreground"
                                            >
                                                Open
                                            </Link>
                                        </div>

                                        {project.description && (
                                            <p className="mt-2.5 line-clamp-2 text-xs leading-relaxed text-muted">
                                                {project.description}
                                            </p>
                                        )}

                                        {project.repositories.length > 0 && (
                                            <div className="mt-4 flex flex-wrap gap-2">
                                                {project.repositories.map((repo) => (
                                                    <Link
                                                        key={repo.id}
                                                        href={`/${repo.fullPath}`}
                                                        className="inline-flex items-center gap-1.5 rounded-lg bg-surface px-2.5 py-1.5 text-xs text-ink transition hover:bg-brand-subtle hover:text-brand"
                                                    >
                                                        <span className="font-mono">{repo.name}</span>
                                                        <span className="rounded bg-subtle px-1.5 py-0.5 text-[10px] font-medium uppercase text-muted">
                                                            {repo.kindShortLabel}
                                                        </span>
                                                    </Link>
                                                ))}
                                            </div>
                                        )}
                                    </div>
                                </div>
                            ))}
                        </div>
                    )}
                </section>

                <section aria-label="Sub-organizations" className="rounded-xl bg-surface p-6">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <div>
                            <h2 className="text-base font-semibold text-ink">Sub-organizations</h2>
                            <p className="mt-0.5 text-xs text-muted">
                                Organize clients, divisions, or product groups directly under /{organization.fullPath}.
                            </p>
                        </div>

                        {organization.canCreateChild && (
                            <Link
                                href={`/${organization.fullPath}/-/new`}
                                className="rounded-lg bg-subtle px-3.5 py-2 text-xs font-medium text-ink transition hover:bg-ink/10"
                            >
                                New sub-organization
                            </Link>
                        )}
                    </div>

                    {children.length === 0 ? (
                        <div className="mt-4 rounded-xl bg-canvas/55 px-5 py-8 text-center">
                            <p className="text-sm font-medium text-ink">No sub-organizations yet</p>
                            <p className="mt-1 text-xs text-muted">
                                {organization.canCreateChild
                                    ? 'Create a sub-organization to isolate client workspaces or teams while retaining parent oversight.'
                                    : 'Sub-organizations created under this namespace will appear here.'}
                            </p>
                        </div>
                    ) : (
                        <div className="mt-4 grid gap-3 md:grid-cols-2 xl:grid-cols-3">
                            {children.map((child) => (
                                <div
                                    key={child.id}
                                    className="flex flex-col justify-between rounded-xl bg-canvas/55 p-4 transition hover:bg-canvas/80"
                                >
                                    <div>
                                        <Link href={`/${child.fullPath}`} className="group flex items-center gap-3">
                                            <div className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-brand-subtle text-xs font-semibold text-brand">
                                                {child.initials}
                                            </div>
                                            <div className="min-w-0">
                                                <p className="truncate text-sm font-semibold text-ink transition group-hover:text-brand">
                                                    {child.name}
                                                </p>
                                                <p className="truncate font-mono text-xs text-muted">
                                                    /{child.fullPath}
                                                </p>
                                            </div>
                                        </Link>

                                        {child.description && (
                                            <p className="mt-3 line-clamp-2 text-xs leading-relaxed text-muted">
                                                {child.description}
                                            </p>
                                        )}
                                    </div>

                                    <div className="mt-4 flex items-center justify-between gap-2 text-xs text-muted">
                                        <span>
                                            {child.membersCount} {child.membersCount === 1 ? 'member' : 'members'}
                                            {child.childrenCount > 0 && ` · ${child.childrenCount} sub`}
                                        </span>
                                        <Link
                                            href={`/${child.fullPath}`}
                                            className="font-medium text-brand hover:underline"
                                        >
                                            Open →
                                        </Link>
                                    </div>
                                </div>
                            ))}
                        </div>
                    )}
                </section>

                <section className="rounded-xl bg-surface p-6">
                    <div className="flex items-center justify-between gap-3">
                        <div>
                            <h2 className="text-base font-semibold text-ink">Team members</h2>
                            <p className="mt-0.5 text-xs text-muted">
                                Direct and inherited members with access to {organization.name}.
                            </p>
                        </div>

                        {organization.canManage && (
                            <Link
                                href={`/${organization.fullPath}/-/settings#members`}
                                className="text-xs font-medium text-brand transition hover:underline"
                            >
                                Manage members
                            </Link>
                        )}
                    </div>

                    {members.length === 0 ? (
                        <div className="mt-4 rounded-xl bg-canvas/55 px-5 py-8 text-center">
                            <p className="text-sm font-medium text-ink">No members assigned yet</p>
                            <p className="mt-1 text-xs text-muted">
                                Add an owner or team member in Organization Settings.
                            </p>
                        </div>
                    ) : (
                        <div className="mt-4 overflow-x-auto">
                            <table className="w-full text-left text-sm">
                                <thead>
                                    <tr className="text-xs font-medium uppercase tracking-wider text-muted">
                                        <th className="py-2.5 pr-4">Member</th>
                                        <th className="px-4 py-2.5">Role</th>
                                        <th className="py-2.5 pl-4 text-right">Joined</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-line">
                                    {members.map((member) => (
                                        <tr key={member.id}>
                                            <td className="py-3.5 pr-4">
                                                <div className="flex items-center gap-3">
                                                    <Avatar
                                                        user={{
                                                            name: member.name,
                                                            initials: member.initials,
                                                            avatar_url: member.avatarUrl,
                                                        }}
                                                        size="sm"
                                                    />
                                                    <div className="min-w-0">
                                                        <div className="flex items-center gap-2">
                                                            <p className="truncate font-medium text-ink">
                                                                {member.name}
                                                            </p>
                                                            {member.isSelf && (
                                                                <span className="rounded-full bg-subtle px-2 py-0.5 text-[11px] text-muted">
                                                                    You
                                                                </span>
                                                            )}
                                                        </div>
                                                        <p className="truncate text-xs text-muted">{member.email}</p>
                                                    </div>
                                                </div>
                                            </td>
                                            <td className="px-4 py-3.5">
                                                <div className="flex flex-wrap items-center gap-1.5">
                                                    <span
                                                        className={`rounded-full px-2.5 py-0.5 text-xs font-medium ${
                                                            member.role === 'owner'
                                                                ? 'bg-brand-subtle text-brand'
                                                                : 'bg-subtle text-ink'
                                                        }`}
                                                    >
                                                        {member.roleLabel}
                                                    </span>
                                                    {member.isInherited && member.inheritedFrom && (
                                                        <span className="text-xs text-muted">
                                                            via {member.inheritedFrom}
                                                        </span>
                                                    )}
                                                </div>
                                            </td>
                                            <td className="py-3.5 pl-4 text-right text-xs text-muted">
                                                {formatAdminDate(member.joinedAt)}
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        </div>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
