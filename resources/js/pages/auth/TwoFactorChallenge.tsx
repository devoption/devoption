import { Link, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { DevOptionLogo } from '../../components/DevOptionLogo';
import { ThemeToggle } from '../../components/ThemeToggle';

export default function TwoFactorChallenge() {
    const [usingRecovery, setUsingRecovery] = useState(false);
    const { data, setData, post, processing, errors, reset, clearErrors } = useForm({
        code: '',
        recovery_code: '',
    });

    function toggleMode() {
        setUsingRecovery((prev) => !prev);
        reset();
        clearErrors();
    }

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        post('/two-factor-challenge', {
            onError: () => reset(),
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
                    <h1 className="mt-3 text-2xl font-medium tracking-tight">Two-factor authentication</h1>
                    <p className="mt-1 text-sm text-muted">
                        {usingRecovery
                            ? 'Enter one of your saved emergency recovery codes.'
                            : 'Enter the 6-digit code from your authenticator app.'}
                    </p>
                </div>

                <div className="rounded-xl bg-surface p-6">
                    <form
                        action="/two-factor-challenge"
                        method="post"
                        onSubmit={submit}
                        className="flex flex-col gap-4"
                    >
                        {usingRecovery ? (
                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="recovery_code" className="text-sm font-medium text-ink">
                                    Recovery code
                                </label>
                                <input
                                    id="recovery_code"
                                    type="text"
                                    name="recovery_code"
                                    autoComplete="one-time-code"
                                    placeholder="xxxxx-xxxxx"
                                    required
                                    autoFocus
                                    value={data.recovery_code}
                                    onChange={(event) => setData('recovery_code', event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 font-mono text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {errors.recovery_code && <p className="text-xs text-danger">{errors.recovery_code}</p>}
                            </div>
                        ) : (
                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="code" className="text-sm font-medium text-ink">
                                    Authentication code
                                </label>
                                <input
                                    id="code"
                                    type="text"
                                    name="code"
                                    inputMode="numeric"
                                    autoComplete="one-time-code"
                                    placeholder="000000"
                                    required
                                    autoFocus
                                    value={data.code}
                                    onChange={(event) => setData('code', event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 font-mono text-base tracking-widest text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {errors.code && <p className="text-xs text-danger">{errors.code}</p>}
                            </div>
                        )}

                        <button
                            type="submit"
                            disabled={processing}
                            className="mt-1 w-full rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground outline-none transition hover:bg-brand-hover focus-visible:ring-2 focus-visible:ring-brand focus-visible:ring-offset-2 focus-visible:ring-offset-surface disabled:opacity-50"
                        >
                            {processing ? 'Verifying...' : 'Verify'}
                        </button>

                        <button
                            type="button"
                            onClick={toggleMode}
                            className="text-center text-xs font-medium text-muted transition hover:text-brand"
                        >
                            {usingRecovery ? 'Use an authentication code instead' : 'Use a recovery code'}
                        </button>
                    </form>
                </div>

                <p className="mt-6 text-center text-sm text-muted">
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
