import { Link, useForm, usePage } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { DevOptionLogo } from '../../components/DevOptionLogo';
import { ThemeToggle } from '../../components/ThemeToggle';
import type { SharedProps } from '../../types';

export default function ForgotPassword() {
    const { status } = usePage<SharedProps>().props;
    const { data, setData, post, processing, errors } = useForm({
        email: '',
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        post('/forgot-password');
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
                    <h1 className="mt-3 text-2xl font-medium tracking-tight">Reset your password</h1>
                    <p className="mt-1 text-sm text-muted">
                        Enter your email and we&apos;ll send you a link to set a new password.
                    </p>
                </div>

                <div className="rounded-xl bg-surface p-6">
                    {status && (
                        <p className="mb-4 rounded-lg bg-success-bg px-3 py-2 text-sm text-success-text">{status}</p>
                    )}

                    <form action="/forgot-password" method="post" onSubmit={submit} className="flex flex-col gap-4">
                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="email" className="text-sm font-medium text-ink">
                                Email
                            </label>
                            <input
                                id="email"
                                type="email"
                                name="email"
                                autoComplete="username"
                                required
                                autoFocus
                                value={data.email}
                                onChange={(event) => setData('email', event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {errors.email && <p className="text-xs text-danger">{errors.email}</p>}
                        </div>

                        <button
                            type="submit"
                            disabled={processing}
                            className="mt-1 w-full rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground outline-none transition hover:bg-brand-hover focus-visible:ring-2 focus-visible:ring-brand focus-visible:ring-offset-2 focus-visible:ring-offset-surface disabled:opacity-50"
                        >
                            {processing ? 'Sending link...' : 'Email reset link'}
                        </button>
                    </form>
                </div>

                <p className="mt-6 text-center text-sm text-muted">
                    Remembered it?{' '}
                    <Link
                        href="/login"
                        className="font-medium text-brand underline decoration-brand/40 underline-offset-4 transition hover:decoration-brand"
                    >
                        Back to log in
                    </Link>
                </p>
            </div>
        </div>
    );
}
