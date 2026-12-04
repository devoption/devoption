import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { DevOptionLogo } from '../../components/DevOptionLogo';
import { ThemeToggle } from '../../components/ThemeToggle';

export default function Register() {
    const { data, setData, post, processing, errors, reset } = useForm({
        first_name: '',
        last_name: '',
        email: '',
        password: '',
        password_confirmation: '',
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        post('/register', {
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
                    <h1 className="mt-3 text-2xl font-medium tracking-tight">Create an account</h1>
                    <p className="mt-1 text-sm text-muted">Enter your details below to get started.</p>
                </div>

                <div className="rounded-xl bg-surface p-6">
                    <form action="/register" method="post" onSubmit={submit} className="flex flex-col gap-4">
                        <div className="grid grid-cols-2 gap-3">
                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="first_name" className="text-sm font-medium text-ink">
                                    First name
                                </label>
                                <input
                                    id="first_name"
                                    type="text"
                                    name="first_name"
                                    autoComplete="given-name"
                                    required
                                    autoFocus
                                    value={data.first_name}
                                    onChange={(event) => setData('first_name', event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {errors.first_name && <p className="text-xs text-danger">{errors.first_name}</p>}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="last_name" className="text-sm font-medium text-ink">
                                    Last name
                                </label>
                                <input
                                    id="last_name"
                                    type="text"
                                    name="last_name"
                                    autoComplete="family-name"
                                    required
                                    value={data.last_name}
                                    onChange={(event) => setData('last_name', event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {errors.last_name && <p className="text-xs text-danger">{errors.last_name}</p>}
                            </div>
                        </div>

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
                                value={data.email}
                                onChange={(event) => setData('email', event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {errors.email && <p className="text-xs text-danger">{errors.email}</p>}
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="password" className="text-sm font-medium text-ink">
                                Password
                            </label>
                            <input
                                id="password"
                                type="password"
                                name="password"
                                autoComplete="new-password"
                                required
                                value={data.password}
                                onChange={(event) => setData('password', event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {errors.password && <p className="text-xs text-danger">{errors.password}</p>}
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="password_confirmation" className="text-sm font-medium text-ink">
                                Confirm password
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
                            {processing ? 'Creating account...' : 'Create account'}
                        </button>
                    </form>
                </div>

                <p className="mt-6 text-center text-sm text-muted">
                    Already have an account?{' '}
                    <Link
                        href="/login"
                        className="font-medium text-brand underline decoration-brand/40 underline-offset-4 transition hover:decoration-brand"
                    >
                        Log in
                    </Link>
                </p>
            </div>
        </div>
    );
}
