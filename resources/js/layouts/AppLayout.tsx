import { Link, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useState } from 'react';

import { DevOptionLogo } from '../components/DevOptionLogo';
import { ImpersonationBanner } from '../components/ImpersonationBanner';
import { UserMenu } from '../components/UserMenu';
import type { SharedProps } from '../types';

export interface BreadcrumbItem {
    label: string;
    href?: string;
}

interface Props {
    title?: string;
    description?: string;
    breadcrumbs?: BreadcrumbItem[];
    actions?: ReactNode;
    children: ReactNode;
}

export function AppLayout({ title, description, breadcrumbs, actions, children }: Props) {
    const page = usePage<SharedProps>();
    const user = page.props.auth.user;
    const impersonating = page.props.auth.impersonating;
    const pendingUsersCount = page.props.admin?.pendingUsersCount ?? 0;
    const flashToast = typeof page.flash.toast === 'string' ? page.flash.toast : null;
    const [dismissedToast, setDismissedToast] = useState<string | null>(null);

    useEffect(() => {
        setDismissedToast(null);
    }, [flashToast]);

    const visibleToast = flashToast && flashToast !== dismissedToast ? flashToast : null;
    const hasPageHeader = Boolean(title || description || (breadcrumbs && breadcrumbs.length > 0) || actions);

    return (
        <div className="min-h-screen bg-canvas text-ink">
            <header className="sticky top-0 z-40 bg-subtle/95 backdrop-blur-xs">
                <div className="flex h-18 w-full items-center justify-between px-6 lg:px-8">
                    <div className="flex min-w-0 items-center gap-3 sm:gap-6">
                        <Link href="/dashboard" className="inline-flex shrink-0 items-center text-ink">
                            <DevOptionLogo className="h-7 w-auto" />
                        </Link>
                        {user && (
                            <Link
                                href="/ideas"
                                aria-current={page.url.startsWith('/ideas') ? 'page' : undefined}
                                className="rounded-lg px-2.5 py-1.5 text-sm font-medium text-muted transition hover:bg-ink/10 hover:text-ink aria-[current=page]:bg-surface aria-[current=page]:text-ink"
                            >
                                Ideas
                            </Link>
                        )}
                    </div>

                    <div className="flex items-center gap-3">
                        {user && (
                            <UserMenu user={user} pendingUsersCount={pendingUsersCount} impersonating={impersonating} />
                        )}
                    </div>
                </div>
                {user && impersonating && <ImpersonationBanner name={user.name} />}
            </header>

            {hasPageHeader && (
                <div className="bg-subtle/45">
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

                            {title && <h1 className="text-2xl font-semibold tracking-tight text-ink">{title}</h1>}
                            {description && <p className="mt-1 text-sm text-muted">{description}</p>}
                        </div>

                        {actions && <div className="flex shrink-0 items-center gap-2.5">{actions}</div>}
                    </div>
                </div>
            )}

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
    );
}
