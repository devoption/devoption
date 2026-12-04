import { Link, router, usePage } from '@inertiajs/react';

import { DevOptionLogo } from '../../components/DevOptionLogo';
import { ThemeToggle } from '../../components/ThemeToggle';
import type { SharedProps } from '../../types';

export default function PendingApproval() {
    const { auth } = usePage<SharedProps>().props;
    const user = auth.user;

    return (
        <div className="relative flex min-h-screen flex-col items-center justify-center bg-canvas px-6 py-12 text-ink">
            <div className="absolute top-6 right-6">
                <ThemeToggle />
            </div>

            <div className="w-full max-w-md">
                <div className="mb-8 text-center">
                    <Link href="/" className="inline-flex items-center justify-center text-ink">
                        <DevOptionLogo className="h-8 w-auto" />
                    </Link>
                </div>

                <div className="rounded-xl bg-surface p-8 text-center">
                    <div className="mx-auto inline-flex items-center gap-2 rounded-full bg-warning-bg px-3 py-1 text-xs font-medium text-warning-text">
                        <span className="size-1.5 rounded-full bg-warning-text" />
                        Pending administrator approval
                    </div>

                    <h1 className="mt-4 text-2xl font-semibold tracking-tight text-ink">
                        Your account is waiting for access
                    </h1>

                    <p className="mt-2.5 text-sm leading-relaxed text-muted">
                        {user ? (
                            <>
                                Hi <span className="font-medium text-ink">{user.first_name}</span>, your account (
                                <span className="font-medium text-ink">{user.email}</span>) has been created, but new
                                accounts start without workspace access until an administrator approves them and assigns
                                a role.
                            </>
                        ) : (
                            'Your account has been created, but new accounts start without workspace access until an administrator approves them and assigns a role.'
                        )}
                    </p>

                    <div className="mt-6 flex flex-col gap-2.5 sm:flex-row sm:justify-center">
                        <button
                            type="button"
                            onClick={() => router.visit('/pending-approval', { preserveState: false })}
                            className="rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground outline-none transition hover:bg-brand-hover focus-visible:ring-2 focus-visible:ring-brand focus-visible:ring-offset-2 focus-visible:ring-offset-surface"
                        >
                            Check approval status
                        </button>

                        <Link
                            href="/logout"
                            method="post"
                            as="button"
                            className="rounded-lg bg-subtle px-4 py-2.5 text-sm font-medium text-ink transition hover:bg-ink/10"
                        >
                            Log out
                        </Link>
                    </div>
                </div>
            </div>
        </div>
    );
}
