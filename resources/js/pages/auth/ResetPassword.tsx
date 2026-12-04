import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { DevOptionLogo } from '../../components/DevOptionLogo';
import { ThemeToggle } from '../../components/ThemeToggle';

interface Props {
    token: string;
    email: string;
    expired: boolean;
}

export default function ResetPassword({ token, email, expired }: Props) {
    const { data, setData, post, processing, errors, reset } = useForm({
        token,
        email,
        password: '',
        password_confirmation: '',
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        post('/reset-password', {
            onError: () => reset('password', 'password_confirmation'),
        });
    }

    return (
        <div className="relative flex min-h-screen flex-col items-center justify-center bg-canvas px-6 py-12 text-ink">
            <div className="absolute top-6 right-6">
                <ThemeToggle />
            </div>

            <div className="w-full max-w-sm">
                <div className="mb-8 text-center">
                    <Link href="/" className="inline-flex items-center justify-center text-ink">
                        <DevOptionLogo className="h-8 w-auto" />
                    </Link>
                    <h1 className="mt-3 text-2xl font-medium tracking-tight">Choose a new password</h1>
                    <p className="mt-1 text-sm text-muted">
                        {expired
                            ? 'This reset link is invalid or has expired.'
                            : 'Enter a new password for your account below.'}
                    </p>
                </div>

                <div className="rounded-xl bg-surface p-6">
                    {expired ? (
                        <div className="flex flex-col gap-4 text-center">
                            <p className="text-sm text-muted">
                                Password reset links expire after 60 minutes and can only be used once.
                            </p>
                            <Link
                                href="/forgot-password"
                                className="w-full rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                            >
                                Request a new link
                            </Link>
                        </div>
                    ) : (
                        <form action="/reset-password" method="post" onSubmit={submit} className="flex flex-col gap-4">
                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="email" className="text-sm font-medium text-ink">
                                    Email
                                </label>
                                <input
                                    id="email"
                                    type="email"
                                    name="email"
                                    autoComplete="username"
                                    readOnly
                                    value={data.email}
                                    className="w-full rounded-lg bg-subtle px-4 py-3 text-base text-muted outline-none"
                                />
                                {errors.email && <p className="text-xs text-danger">{errors.email}</p>}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="password" className="text-sm font-medium text-ink">
                                    New password
                                </label>
                                <input
                                    id="password"
                                    type="password"
                                    name="password"
                                    autoComplete="new-password"
                                    required
                                    autoFocus
                                    value={data.password}
                                    onChange={(event) => setData('password', event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {errors.password && <p className="text-xs text-danger">{errors.password}</p>}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="password_confirmation" className="text-sm font-medium text-ink">
                                    Confirm new password
                                </label>
                                <input
                                    id="password_confirmation"
                                    type="password"
                                    name="password_confirmation"
                                    autoComplete="new-password"
                                    required
                                    value={data.password_confirmation}
                                    onChange={(event) => setData('password_confirmation', event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                            </div>

                            <button
                                type="submit"
                                disabled={processing}
                                className="mt-1 w-full rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground outline-none transition hover:bg-brand-hover focus-visible:ring-2 focus-visible:ring-brand focus-visible:ring-offset-2 focus-visible:ring-offset-surface disabled:opacity-50"
                            >
                                {processing ? 'Resetting password...' : 'Reset password'}
                            </button>
                        </form>
                    )}
                </div>
            </div>
        </div>
    );
}
