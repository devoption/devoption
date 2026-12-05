import { Link, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useState } from 'react';

import { DevOptionLogo } from '../components/DevOptionLogo';
import { UserMenu } from '../components/UserMenu';
import type { SharedProps } from '../types';
import type { BreadcrumbItem } from './AppLayout';

interface Props {
    title: string;
    description?: string;
    breadcrumbs?: BreadcrumbItem[];
    actions?: ReactNode;
    children: ReactNode;
}

interface NavItem {
    label: string;
    href: string;
    active: boolean;
    badge?: number;
    icon: ReactNode;
}

export function AdminLayout({ title, description, breadcrumbs, actions, children }: Props) {
    const page = usePage<SharedProps>();
    const user = page.props.auth.user;
    const pendingUsersCount = page.props.admin?.pendingUsersCount ?? 0;
    const [sidebarOpen, setSidebarOpen] = useState(false);

    const flashToast = typeof page.flash.toast === 'string' ? page.flash.toast : null;
    const [dismissedToast, setDismissedToast] = useState<string | null>(null);

    useEffect(() => {
        setDismissedToast(null);
    }, [flashToast]);

    const visibleToast = flashToast && flashToast !== dismissedToast ? flashToast : null;

    const pathname = page.url.split('?')[0];

    const generalNav: NavItem[] = [
        {
            label: 'Overview',
            href: '/admin',
            active: pathname === '/admin' || pathname === '/admin/',
            icon: (
                <svg
                    className="size-4 shrink-0"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.75"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    aria-hidden="true"
                >
                    <rect width="7" height="9" x="3" y="3" rx="1" />
                    <rect width="7" height="5" x="14" y="3" rx="1" />
                    <rect width="7" height="9" x="14" y="12" rx="1" />
                    <rect width="7" height="5" x="3" y="16" rx="1" />
                </svg>
            ),
        },
    ];

    const accessNav: NavItem[] = [
        {
            label: 'Users',
            href: '/admin/users',
            active: pathname === '/admin/users' || pathname.startsWith('/admin/users/'),
            badge: pendingUsersCount > 0 ? pendingUsersCount : undefined,
            icon: (
                <svg
                    className="size-4 shrink-0"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.75"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    aria-hidden="true"
                >
                    <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
                    <circle cx="9" cy="7" r="4" />
                    <path d="M22 21v-2a4 4 0 0 0-3-3.87" />
                    <path d="M16 3.13a4 4 0 0 1 0 7.75" />
                </svg>
            ),
        },
        {
            label: 'Roles & Permissions',
            href: '/admin/roles',
            active: pathname === '/admin/roles',
            icon: (
                <svg
                    className="size-4 shrink-0"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.75"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    aria-hidden="true"
                >
                    <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10" />
                    <path d="m9 12 2 2 4-4" />
                </svg>
            ),
        },
        ...(user?.is_admin
            ? [
                  {
                      label: 'Authentication',
                      href: '/admin/auth',
                      active: pathname === '/admin/auth',
                      icon: (
                          <svg
                              className="size-4 shrink-0"
                              viewBox="0 0 24 24"
                              fill="none"
                              stroke="currentColor"
                              strokeWidth="1.75"
                              strokeLinecap="round"
                              strokeLinejoin="round"
                              aria-hidden="true"
                          >
                              <rect x="5" y="11" width="14" height="10" rx="2" />
                              <path d="M8 11V7a4 4 0 0 1 8 0v4m-4 4v2" />
                          </svg>
                      ),
                  },
              ]
            : []),
    ];

    const workspaceNav: NavItem[] = [
        ...(user?.is_admin
            ? [
                  {
                      label: 'Infrastructure',
                      href: '/admin/infrastructure',
                      active: pathname === '/admin/infrastructure' || pathname.startsWith('/admin/infrastructure/'),
                      icon: (
                          <svg
                              className="size-4 shrink-0"
                              viewBox="0 0 24 24"
                              fill="none"
                              stroke="currentColor"
                              strokeWidth="1.75"
                              strokeLinecap="round"
                              strokeLinejoin="round"
                              aria-hidden="true"
                          >
                              <rect x="3" y="3" width="18" height="6" rx="2" />
                              <rect x="3" y="15" width="18" height="6" rx="2" />
                              <path d="M7 6h.01M7 18h.01M12 9v6" />
                          </svg>
                      ),
                  },
                  {
                      label: 'System email',
                      href: '/admin/mail',
                      active: pathname === '/admin/mail',
                      icon: (
                          <svg
                              className="size-4 shrink-0"
                              viewBox="0 0 24 24"
                              fill="none"
                              stroke="currentColor"
                              strokeWidth="1.75"
                              strokeLinecap="round"
                              strokeLinejoin="round"
                              aria-hidden="true"
                          >
                              <rect x="3" y="5" width="18" height="14" rx="2" />
                              <path d="m3 7 9 6 9-6" />
                          </svg>
                      ),
                  },
              ]
            : []),

        {
            label: 'Pipelines',
            href: '/admin/pipelines',
            active: pathname === '/admin/pipelines',
            icon: (
                <svg
                    className="size-4 shrink-0"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.75"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    aria-hidden="true"
                >
                    <rect x="3" y="3" width="6" height="6" rx="1" />
                    <rect x="15" y="15" width="6" height="6" rx="1" />
                    <path d="M6 9v6a3 3 0 0 0 3 3h6M13 5h8m-8 4h5" />
                </svg>
            ),
        },
        {
            label: 'Organizations',
            href: '/admin/organizations',
            active: pathname === '/admin/organizations',
            icon: (
                <svg
                    className="size-4 shrink-0"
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
            ),
        },
    ];

    function renderNavSection(heading: string, items: NavItem[]) {
        return (
            <div>
                <p className="px-3 text-[11px] font-semibold uppercase tracking-wider text-muted/75">{heading}</p>
                <ul className="mt-2 space-y-1">
                    {items.map((item) => (
                        <li key={item.href}>
                            <Link
                                href={item.href}
                                onClick={() => setSidebarOpen(false)}
                                className={`flex items-center justify-between gap-2.5 rounded-lg px-3 py-2 text-sm font-medium transition ${
                                    item.active
                                        ? 'bg-brand-subtle text-brand'
                                        : 'text-muted hover:bg-ink/6 hover:text-ink'
                                }`}
                            >
                                <span className="inline-flex min-w-0 items-center gap-2.5">
                                    {item.icon}
                                    <span className="truncate">{item.label}</span>
                                </span>

                                {item.badge !== undefined && (
                                    <span className="inline-flex min-w-5 shrink-0 items-center justify-center rounded-full bg-warning-bg px-1.5 py-0.5 text-xs font-semibold text-warning-text">
                                        {item.badge}
                                    </span>
                                )}
                            </Link>
                        </li>
                    ))}
                </ul>
            </div>
        );
    }

    const sidebarContent = (
        <div className="flex h-full flex-col justify-between px-3 py-5">
            <nav aria-label="Admin navigation" className="space-y-6">
                {renderNavSection('General', generalNav)}
                {renderNavSection('Access Control', accessNav)}
                {renderNavSection('Platform', workspaceNav)}
            </nav>

            <div className="pt-4">
                <Link
                    href="/dashboard"
                    onClick={() => setSidebarOpen(false)}
                    className="flex items-center gap-2.5 rounded-lg bg-canvas/60 px-3 py-2.5 text-sm font-medium text-muted transition hover:bg-canvas hover:text-ink"
                >
                    <svg
                        className="size-4 shrink-0"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="1.75"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        aria-hidden="true"
                    >
                        <path d="m15 18-6-6 6-6" />
                    </svg>
                    Back to Workspace
                </Link>
            </div>
        </div>
    );

    return (
        <div className="min-h-screen bg-canvas text-ink">
            <header className="fixed inset-x-0 top-0 z-40 h-18 bg-subtle/95 backdrop-blur-xs">
                <div className="flex h-full w-full items-center justify-between px-4 sm:px-6 lg:px-8">
                    <div className="flex items-center gap-3">
                        <button
                            type="button"
                            onClick={() => setSidebarOpen((open) => !open)}
                            aria-label="Toggle admin sidebar"
                            aria-expanded={sidebarOpen}
                            className="inline-flex size-9 items-center justify-center rounded-lg text-muted transition hover:bg-ink/6 hover:text-ink lg:hidden"
                        >
                            <svg
                                className="size-5"
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="1.75"
                                strokeLinecap="round"
                                strokeLinejoin="round"
                                aria-hidden="true"
                            >
                                <line x1="4" x2="20" y1="6" y2="6" />
                                <line x1="4" x2="20" y1="12" y2="12" />
                                <line x1="4" x2="20" y1="18" y2="18" />
                            </svg>
                        </button>

                        <Link href="/dashboard" className="inline-flex items-center text-ink">
                            <DevOptionLogo className="h-7 w-auto" />
                        </Link>

                        <span className="hidden rounded-md bg-brand-subtle px-2 py-0.5 text-[11px] font-semibold uppercase tracking-wider text-brand sm:inline-flex">
                            Admin
                        </span>
                    </div>

                    <div className="flex items-center gap-3">
                        {user && <UserMenu user={user} pendingUsersCount={pendingUsersCount} />}
                    </div>
                </div>
            </header>

            <aside className="fixed top-18 bottom-0 left-0 z-30 hidden w-64 overflow-y-auto bg-subtle/65 lg:block">
                {sidebarContent}
            </aside>

            {sidebarOpen && (
                <div className="fixed inset-0 z-30 lg:hidden">
                    <div
                        className="fixed inset-0 bg-nord-0/50 backdrop-blur-xs"
                        onClick={() => setSidebarOpen(false)}
                        aria-hidden="true"
                    />
                    <aside className="fixed top-18 bottom-0 left-0 z-40 w-64 overflow-y-auto bg-subtle shadow-2xl">
                        {sidebarContent}
                    </aside>
                </div>
            )}

            <div className="pt-18 lg:pl-64">
                <div className="bg-subtle/40">
                    <div className="flex w-full flex-wrap items-end justify-between gap-4 px-6 py-6 lg:px-8">
                        <div className="min-w-0">
                            {breadcrumbs && breadcrumbs.length > 0 && (
                                <nav aria-label="Breadcrumb" className="mb-2 flex items-center gap-1.5 text-xs">
                                    {breadcrumbs.map((crumb, index) => (
                                        <span key={crumb.label} className="inline-flex items-center gap-1.5">
                                            {index > 0 && (
                                                <span aria-hidden="true" className="text-muted/50">
                                                    /
                                                </span>
                                            )}
                                            {crumb.href ? (
                                                <Link
                                                    href={crumb.href}
                                                    className="font-medium text-muted transition hover:text-brand"
                                                >
                                                    {crumb.label}
                                                </Link>
                                            ) : (
                                                <span className="font-medium text-brand">{crumb.label}</span>
                                            )}
                                        </span>
                                    ))}
                                </nav>
                            )}

                            <h1 className="text-2xl font-semibold tracking-tight text-ink">{title}</h1>
                            {description && <p className="mt-1 text-sm text-muted">{description}</p>}
                        </div>

                        {actions && <div className="flex shrink-0 items-center gap-2.5">{actions}</div>}
                    </div>
                </div>

                <main className="w-full px-6 py-8 lg:px-8">
                    {visibleToast && (
                        <div
                            role="status"
                            className="mb-6 flex items-center justify-between rounded-lg bg-success-bg px-4 py-2.5 text-sm text-success-text"
                        >
                            <span>{visibleToast}</span>
                            <button
                                type="button"
                                onClick={() => setDismissedToast(visibleToast)}
                                aria-label="Dismiss notification"
                                className="ml-4 text-xs opacity-70 transition hover:opacity-100"
                            >
                                Dismiss
                            </button>
                        </div>
                    )}

                    {children}
                </main>
            </div>
        </div>
    );
}
