import { useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AppSelect, type SelectOption } from '../../components/AppSelect';
import { AdminLayout } from '../../layouts/AdminLayout';

type TwoFactorPolicy = 'optional' | 'admins' | 'everyone';

interface Props {
    registrationEnabled: boolean;
    twoFactorPolicy: TwoFactorPolicy;
    googleEnabled: boolean;
    googleClientId: string | null;
    googleSecretSaved: boolean;
    googleCallbackUrl: string;
}

const policies: SelectOption<TwoFactorPolicy>[] = [
    { value: 'optional', label: 'Optional' },
    { value: 'admins', label: 'Required for administrators' },
    { value: 'everyone', label: 'Required for all users' },
];

const action =
    'rounded-lg bg-brand px-4 py-2.5 text-sm font-semibold text-brand-foreground transition hover:bg-brand-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand disabled:opacity-50';
const input =
    'w-full rounded-lg bg-input px-3.5 py-2.5 text-base text-ink outline-none focus:ring-2 focus:ring-brand/50';
const checkbox = 'size-4 shrink-0 accent-brand';

export default function Authentication(settings: Props) {
    const policy = useForm({
        registration_enabled: settings.registrationEnabled,
        two_factor_policy: settings.twoFactorPolicy,
    });
    const google = useForm({
        enabled: settings.googleEnabled,
        client_id: settings.googleClientId ?? '',
        client_secret: '',
    });
    const [copyStatus, setCopyStatus] = useState('');

    function savePolicy(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        policy.patch('/admin/auth', {
            preserveScroll: true,
            onSuccess: () => policy.setDefaults(),
        });
    }

    function saveGoogle(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        google.put('/admin/auth/google', {
            preserveScroll: true,
            onSuccess: () => {
                google.setDefaults({ ...google.data, client_secret: '' });
                google.setData('client_secret', '');
            },
            onError: () => google.setData('client_secret', ''),
        });
    }

    return (
        <AdminLayout
            title="Authentication"
            description="Control who can register, when two-factor authentication is required, and how people sign in."
            breadcrumbs={[{ label: 'Admin', href: '/admin' }, { label: 'Authentication' }]}
        >
            <div className="max-w-4xl space-y-6">
                <section aria-labelledby="policy-heading" className="space-y-5 rounded-xl bg-surface p-5 sm:p-6">
                    <div>
                        <h2 id="policy-heading" className="font-semibold text-ink">
                            Account access
                        </h2>
                        <p className="mt-1 text-sm text-muted">These rules apply regardless of how a user signs in.</p>
                    </div>
                    <form onSubmit={savePolicy} className="space-y-5">
                        <div className="space-y-1">
                            <label className="flex items-center gap-2.5 text-sm font-medium text-ink">
                                <input
                                    type="checkbox"
                                    className={checkbox}
                                    checked={policy.data.registration_enabled}
                                    onChange={(event) => policy.setData('registration_enabled', event.target.checked)}
                                    aria-describedby="registration-help"
                                />
                                Allow self-registration
                            </label>
                            <p id="registration-help" className="pl-6 text-sm text-muted">
                                New sign-ups still require approval. Administrators can create users with this off.
                            </p>
                        </div>
                        <div className="max-w-md space-y-1.5">
                            <label htmlFor="two-factor-policy" className="block text-sm font-medium text-ink">
                                Two-factor authentication
                            </label>
                            <AppSelect
                                id="two-factor-policy"
                                value={policy.data.two_factor_policy}
                                options={policies}
                                onValueChange={(value) => policy.setData('two_factor_policy', value)}
                                aria-describedby="two-factor-help"
                            />
                            <p id="two-factor-help" className="text-sm text-muted">
                                Users covered by the policy must set up an authenticator before accessing the workspace.
                            </p>
                            {policy.errors.two_factor_policy && (
                                <p role="alert" className="text-sm text-danger">
                                    {policy.errors.two_factor_policy}
                                </p>
                            )}
                        </div>
                        <button type="submit" className={action} disabled={policy.processing || !policy.isDirty}>
                            Save access policy
                        </button>
                    </form>
                </section>

                <section aria-labelledby="methods-heading" className="space-y-5 rounded-xl bg-surface p-5 sm:p-6">
                    <div>
                        <h2 id="methods-heading" className="font-semibold text-ink">
                            Sign-in methods
                        </h2>
                        <p className="mt-1 text-sm text-muted">
                            Password sign-in remains available when a provider is enabled.
                        </p>
                    </div>
                    <form onSubmit={saveGoogle} className="space-y-4 rounded-lg bg-canvas/60 p-4 sm:p-5">
                        <div className="flex flex-wrap items-start justify-between gap-3">
                            <div>
                                <h3 className="text-sm font-semibold text-ink">Google</h3>
                                <p className="mt-1 text-sm text-muted">
                                    Users connect Google from Profile Settings before signing in with it.
                                </p>
                            </div>
                            <label className="flex items-center gap-2.5 text-sm font-medium text-ink">
                                <input
                                    type="checkbox"
                                    className={checkbox}
                                    checked={google.data.enabled}
                                    onChange={(event) => google.setData('enabled', event.target.checked)}
                                />
                                Enable Google sign-in
                            </label>
                        </div>
                        <div className="space-y-1.5">
                            <label htmlFor="google-callback" className="block text-sm font-medium text-ink">
                                Authorized redirect URI
                            </label>
                            <div className="flex flex-wrap items-center gap-2">
                                <input
                                    id="google-callback"
                                    readOnly
                                    value={settings.googleCallbackUrl}
                                    className={input + ' min-w-0 flex-1 font-mono text-sm'}
                                />
                                <button
                                    type="button"
                                    className="rounded-lg bg-subtle px-3.5 py-2 text-sm text-ink hover:bg-ink/10"
                                    onClick={() => {
                                        if (!navigator.clipboard) {
                                            setCopyStatus('Select the URI to copy it.');
                                            return;
                                        }
                                        void navigator.clipboard.writeText(settings.googleCallbackUrl).then(
                                            () => setCopyStatus('Copied'),
                                            () => setCopyStatus('Select the URI to copy it.'),
                                        );
                                    }}
                                >
                                    Copy URI
                                </button>
                            </div>
                            <p aria-live="polite" className="text-xs text-muted">
                                {copyStatus || 'Add this exact URI to your Google OAuth web client.'}
                            </p>
                        </div>
                        <div className="grid gap-4 sm:grid-cols-2">
                            <div className="space-y-1.5">
                                <label htmlFor="google-client-id" className="block text-sm font-medium text-ink">
                                    Client ID
                                </label>
                                <input
                                    id="google-client-id"
                                    type="text"
                                    required
                                    maxLength={255}
                                    autoComplete="off"
                                    spellCheck={false}
                                    value={google.data.client_id}
                                    onChange={(event) => google.setData('client_id', event.target.value)}
                                    className={input}
                                />
                                {google.errors.client_id && (
                                    <p role="alert" className="text-sm text-danger">
                                        {google.errors.client_id}
                                    </p>
                                )}
                            </div>
                            <div className="space-y-1.5">
                                <label htmlFor="google-client-secret" className="block text-sm font-medium text-ink">
                                    Client secret
                                </label>
                                <input
                                    id="google-client-secret"
                                    type="password"
                                    autoComplete="new-password"
                                    required={!settings.googleSecretSaved}
                                    maxLength={512}
                                    placeholder={settings.googleSecretSaved ? 'Saved · leave blank to keep' : undefined}
                                    value={google.data.client_secret}
                                    onChange={(event) => google.setData('client_secret', event.target.value)}
                                    className={input}
                                />
                                {google.errors.client_secret && (
                                    <p role="alert" className="text-sm text-danger">
                                        {google.errors.client_secret}
                                    </p>
                                )}
                            </div>
                        </div>
                        <button type="submit" className={action} disabled={google.processing || !google.isDirty}>
                            Save Google settings
                        </button>
                    </form>
                </section>
            </div>
        </AdminLayout>
    );
}
