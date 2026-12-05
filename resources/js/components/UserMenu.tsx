import { Link } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import type { AuthUser } from '../types';
import { Avatar } from './Avatar';
import { ThemeToggle } from './ThemeToggle';

interface UserMenuProps {
    user: AuthUser;
    pendingUsersCount?: number;
    impersonating?: boolean;
}

export function UserMenu({ user, pendingUsersCount = 0, impersonating = false }: UserMenuProps) {
    const [open, setOpen] = useState(false);
    const containerRef = useRef<HTMLDivElement>(null);

    useEffect(() => {
        if (!open) {
            return;
        }

        function handleClickOutside(event: MouseEvent) {
            if (containerRef.current && !containerRef.current.contains(event.target as Node)) {
                setOpen(false);
            }
        }

        function handleKeyDown(event: KeyboardEvent) {
            if (event.key === 'Escape') {
                setOpen(false);
            }
        }

        document.addEventListener('mousedown', handleClickOutside);
        document.addEventListener('keydown', handleKeyDown);

        return () => {
            document.removeEventListener('mousedown', handleClickOutside);
            document.removeEventListener('keydown', handleKeyDown);
        };
    }, [open]);

    return (
        <div ref={containerRef} className="relative">
            <button
                type="button"
                onClick={() => setOpen((prev) => !prev)}
                aria-expanded={open}
                aria-haspopup="menu"
                aria-label="Account menu"
                className="inline-flex items-center gap-2 rounded-full p-1 pr-2 text-muted transition hover:bg-ink/6 hover:text-ink focus-visible:ring-2 focus-visible:ring-brand outline-none"
            >
                <Avatar user={user} size="sm" />
                <svg
                    className={`size-4 transition-transform ${open ? 'rotate-180' : ''}`}
                    viewBox="0 0 20 20"
                    fill="currentColor"
                    aria-hidden="true"
                >
                    <path
                        fillRule="evenodd"
                        d="M5.22 8.22a.75.75 0 0 1 1.06 0L10 11.94l3.72-3.72a.75.75 0 1 1 1.06 1.06l-4.25 4.25a.75.75 0 0 1-1.06 0L5.22 9.28a.75.75 0 0 1 0-1.06Z"
                        clipRule="evenodd"
                    />
                </svg>
            </button>

            {open && (
                <div
                    role="menu"
                    className="absolute right-0 z-50 mt-2 w-64 origin-top-right rounded-xl bg-surface p-2 shadow-xl ring-1 ring-line"
                >
                    <div className="flex items-center gap-3 rounded-lg bg-canvas/50 px-2.5 py-2.5">
                        <Avatar user={user} size="md" />
                        <div className="min-w-0">
                            <div className="flex items-center gap-1.5">
                                <p className="truncate text-sm font-medium text-ink">{user.name}</p>
                                {user.is_admin && (
                                    <span className="shrink-0 rounded-full bg-brand-subtle px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-brand">
                                        Admin
                                    </span>
                                )}
                            </div>
                            <p className="truncate text-xs text-muted">{user.email}</p>
                        </div>
                    </div>

                    <div className="mt-2 flex flex-col gap-0.5">
                        {user.is_admin && (
                            <Link
                                href="/admin"
                                role="menuitem"
                                onClick={() => setOpen(false)}
                                className="flex w-full items-center justify-between gap-2.5 rounded-lg px-2.5 py-2 text-sm text-ink transition hover:bg-ink/6"
                            >
                                <span className="inline-flex items-center gap-2.5">
                                    <svg
                                        className="size-4 text-muted"
                                        viewBox="0 0 24 24"
                                        fill="none"
                                        stroke="currentColor"
                                        strokeWidth="1.75"
                                        strokeLinecap="round"
                                        strokeLinejoin="round"
                                        aria-hidden="true"
                                    >
                                        <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10" />
                                    </svg>
                                    Admin Dashboard
                                </span>
                                {pendingUsersCount > 0 && (
                                    <span className="inline-flex min-w-5 items-center justify-center rounded-full bg-warning-bg px-1.5 py-0.5 text-xs font-semibold text-warning-text">
                                        {pendingUsersCount}
                                    </span>
                                )}
                            </Link>
                        )}

                        {!impersonating && (
                            <Link
                                href="/settings/profile"
                                role="menuitem"
                                onClick={() => setOpen(false)}
                                className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-sm text-ink transition hover:bg-ink/6"
                            >
                                <svg
                                    className="size-4 text-muted"
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    strokeWidth="1.75"
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                    aria-hidden="true"
                                >
                                    <circle cx="12" cy="8" r="4" />
                                    <path d="M20 21a8 8 0 0 0-16 0" />
                                </svg>
                                Profile Settings
                            </Link>
                        )}

                        <div className="flex items-center justify-between px-2.5 py-2">
                            <span className="text-sm text-muted">Appearance</span>
                            <ThemeToggle />
                        </div>

                        <Link
                            href="/logout"
                            method="post"
                            as="button"
                            role="menuitem"
                            onClick={() => setOpen(false)}
                            className="mt-1 flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-sm text-muted transition hover:bg-ink/6 hover:text-ink"
                        >
                            <svg
                                className="size-4"
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="1.75"
                                strokeLinecap="round"
                                strokeLinejoin="round"
                                aria-hidden="true"
                            >
                                <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
                                <polyline points="16 17 21 12 16 7" />
                                <line x1="21" x2="9" y1="12" y2="12" />
                            </svg>
                            Log out
                        </Link>
                    </div>
                </div>
            )}
        </div>
    );
}
