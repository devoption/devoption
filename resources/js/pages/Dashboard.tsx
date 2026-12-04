import { Link, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppLayout } from '../layouts/AppLayout';
import type { SharedProps } from '../types';

interface WorkspaceOrganization {
    id: number;
    parentId: number | null;
    name: string;
    slug: string;
    fullPath: string;
    initials: string;
    description: string | null;
    role: 'owner' | 'admin' | 'member' | null;
    roleLabel: string | null;
    isMember: boolean;
    isInherited: boolean;
    canManage: boolean;
    membersCount: number;
    childrenCount: number;
    createdAt: string;
}

interface Props {
    organizations: WorkspaceOrganization[];
}

type OrgScope = 'all' | 'mine' | 'support';

const directoryColumns = 'md:grid-cols-[minmax(0,1fr)_4.5rem_4.5rem_9rem_5.5rem]';

function OrganizationCount({ count, singular, plural }: { count: number; singular: string; plural: string }) {
    return (
        <span className="inline-flex items-baseline gap-1 text-xs text-muted md:justify-center">
            <span className="font-medium text-ink tabular-nums md:text-sm">{count}</span>
            <span className="md:sr-only">{count === 1 ? singular : plural}</span>
        </span>
    );
}

function OrganizationRow({ organization: org }: { organization: WorkspaceOrganization }) {
    const href = `/${org.fullPath}`;
    const nameId = `organization-name-${org.id}`;
    const memberAccess = org.isMember && org.roleLabel;

    return (
        <li
            className={`grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 gap-y-2.5 px-4 py-3 transition-colors focus-within:bg-subtle/45 hover:bg-subtle/45 sm:px-5 ${directoryColumns}`}
        >
            <Link
                href={href}
                aria-labelledby={nameId}
                className="group flex min-w-0 items-start gap-3 rounded-md focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-brand"
            >
                <span
                    aria-hidden="true"
                    className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-subtle text-xs font-semibold text-ink"
                >
                    {org.initials}
                </span>
                <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
                        <h3
                            id={nameId}
                            className="inline-flex min-w-0 items-center gap-1.5 text-sm leading-5 font-semibold text-ink transition group-hover:text-brand group-focus-visible:text-brand"
                        >
                            <span className="wrap-anywhere">{org.name}</span>
                            <svg
                                aria-hidden="true"
                                className="size-3 shrink-0 text-muted transition group-hover:text-brand group-focus-visible:text-brand"
                                viewBox="0 0 16 16"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="1.5"
                                strokeLinecap="round"
                                strokeLinejoin="round"
                            >
                                <path d="M3 8h9m-4-4 4 4-4 4" />
                            </svg>
                        </h3>
                        {org.parentId !== null && <span className="text-xs leading-4 text-muted">Sub-org</span>}
                    </div>
                    <p className="font-mono text-xs leading-5 wrap-anywhere text-muted">{href}</p>
                    {org.description && (
                        <p className="mt-0.5 text-xs leading-5 wrap-anywhere text-muted">{org.description}</p>
                    )}
                </div>
            </Link>

            <div className="col-span-2 flex flex-wrap items-center gap-x-4 gap-y-1.5 md:contents">
                <OrganizationCount count={org.membersCount} singular="member" plural="members" />
                <OrganizationCount count={org.childrenCount} singular="sub-org" plural="sub-orgs" />

                <div className="ml-auto min-w-0 md:ml-0">
                    {memberAccess ? (
                        <span
                            className={`inline-flex items-baseline gap-1.5 text-xs font-medium ${org.role === 'owner' ? 'text-brand' : 'text-ink'}`}
                        >
                            {org.roleLabel}
                            {org.isInherited && <span className="font-normal text-muted">· Inherited</span>}
                        </span>
                    ) : (
                        <span className="inline-flex items-center gap-1.5 text-xs font-medium text-warning-text">
                            <span aria-hidden="true" className="size-1.5 shrink-0 rounded-full bg-current" />
                            Support access
                        </span>
                    )}
                </div>
            </div>

            <div className="col-start-2 row-start-1 self-start justify-self-end md:col-start-5 md:self-center">
                {org.canManage && (
                    <Link
                        href={`${href}/-/settings`}
                        aria-label={`Settings for ${org.name}`}
                        className="inline-flex min-h-9 items-center rounded-md px-2.5 text-xs font-medium text-muted transition hover:bg-subtle hover:text-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
                    >
                        Settings
                    </Link>
                )}
            </div>
        </li>
    );
}

export default function Dashboard({ organizations }: Props) {
    const { auth } = usePage<SharedProps>().props;
    const user = auth.user;
    const isAdmin = Boolean(user?.is_admin);

    const [scope, setScope] = useState<OrgScope>('all');

    const myCount = organizations.filter((org) => org.isMember).length;
    const supportCount = organizations.filter((org) => !org.isMember).length;

    const visibleOrganizations = organizations.filter((org) => {
        if (scope === 'mine') {
            return org.isMember;
        }
        if (scope === 'support') {
            return !org.isMember;
        }
        return true;
    });

    const showScopeFilter = isAdmin && organizations.length > 0 && supportCount > 0;

    return (
        <AppLayout
            title={user ? `Welcome, ${user.first_name}` : 'Dashboard'}
            description={
                isAdmin
                    ? 'View your organizations and provide support across all platform organizations.'
                    : 'Select an organization to access its sub-organizations, team, and workspace.'
            }
            breadcrumbs={[{ label: 'Dashboard' }]}
            actions={
                isAdmin ? (
                    <Link
                        href="/organizations/new"
                        className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                    >
                        New organization
                    </Link>
                ) : undefined
            }
        >
            <section aria-labelledby="organizations-heading" className="space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-4">
                    <div>
                        <h2 id="organizations-heading" className="text-base font-semibold text-ink">
                            {isAdmin ? 'Organizations' : 'Your organizations'}
                        </h2>
                        <p className="mt-0.5 text-sm text-muted">
                            {organizations.length === 0
                                ? isAdmin
                                    ? 'Create an organization to group sub-organizations, projects, and teammates.'
                                    : 'You have not been added to an organization yet.'
                                : isAdmin
                                  ? `${myCount} with membership · ${supportCount} with support access`
                                  : `You have access to ${organizations.length} ${organizations.length === 1 ? 'organization' : 'organizations'}.`}
                        </p>
                    </div>

                    {showScopeFilter && (
                        <div
                            role="group"
                            aria-label="Filter organizations"
                            className="flex flex-wrap items-center gap-1 rounded-lg bg-subtle/50 p-1"
                        >
                            {(
                                [
                                    { value: 'all', label: 'All', count: organizations.length },
                                    { value: 'mine', label: 'My organizations', count: myCount },
                                    { value: 'support', label: 'Support access', count: supportCount },
                                ] as const
                            ).map((tab) => (
                                <button
                                    key={tab.value}
                                    type="button"
                                    aria-pressed={scope === tab.value}
                                    onClick={() => setScope(tab.value)}
                                    className={`inline-flex items-center gap-1.5 rounded-md px-1.5 py-1.5 text-xs font-medium transition focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand sm:px-2.5 ${
                                        scope === tab.value ? 'bg-surface text-ink' : 'text-muted hover:text-ink'
                                    }`}
                                >
                                    <span>{tab.label}</span>
                                    <span className="rounded-full bg-subtle px-1.5 py-0.5 text-[11px] text-muted">
                                        {tab.count}
                                    </span>
                                </button>
                            ))}
                        </div>
                    )}
                </div>

                {visibleOrganizations.length === 0 ? (
                    <div className="rounded-xl bg-surface px-6 py-14 text-center">
                        <div className="mx-auto flex size-12 items-center justify-center rounded-xl bg-brand-subtle text-brand">
                            <svg
                                className="size-6"
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="1.75"
                                strokeLinecap="round"
                                strokeLinejoin="round"
                                aria-hidden="true"
                            >
                                <path d="M6 22V4a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v18Z" />
                                <path d="M6 12H4a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2h2" />
                                <path d="M18 9h2a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-2" />
                                <path d="M10 6h4" />
                                <path d="M10 10h4" />
                                <path d="M10 14h4" />
                                <path d="M10 18h4" />
                            </svg>
                        </div>
                        <h3 className="mt-4 text-base font-semibold text-ink">No organizations yet</h3>
                        <p className="mx-auto mt-1.5 max-w-md text-sm text-muted">
                            {isAdmin
                                ? 'Organizations hold sub-organizations, teams, projects, and repositories. Create one now to get started.'
                                : 'An administrator will add you to an organization when your workspace is ready.'}
                        </p>
                        {isAdmin && (
                            <div className="mt-6">
                                <Link
                                    href="/organizations/new"
                                    className="inline-flex rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                                >
                                    Create your first organization
                                </Link>
                            </div>
                        )}
                    </div>
                ) : (
                    <div className="rounded-xl bg-surface/50">
                        <div
                            aria-hidden="true"
                            className={`hidden gap-3 rounded-t-xl bg-subtle/50 px-5 py-2.5 text-xs font-medium text-muted md:grid ${directoryColumns}`}
                        >
                            <span>Organization</span>
                            <span className="text-center">Members</span>
                            <span className="text-center">Sub-orgs</span>
                            <span>Access</span>
                            <span className="pr-2.5 text-right">Manage</span>
                        </div>
                        <ul className="py-1">
                            {visibleOrganizations.map((org) => (
                                <OrganizationRow key={org.id} organization={org} />
                            ))}
                        </ul>
                    </div>
                )}
            </section>
        </AppLayout>
    );
}
