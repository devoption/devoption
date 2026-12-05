import { router, useForm, usePage } from '@inertiajs/react';
import { type ChangeEvent, type FormEvent, useEffect, useRef, useState } from 'react';

import { Avatar } from '../../components/Avatar';
import {
    type PersonalAccessTokenRow,
    PersonalAccessTokensSection,
    type SshKeyRow,
    SshKeysSection,
} from '../../components/settings/GitCredentialsSection';
import { AppLayout } from '../../layouts/AppLayout';
import type { AuthUser, SharedProps } from '../../types';

interface TwoFactorState {
    enabled: boolean;
    required: boolean;
    pending: boolean;
    qrCode: string | null;
    secretKey: string | null;
    recoveryCodes: string[] | null;
    recoveryCodesRemaining: number;
}

interface ProfileProps {
    twoFactor: TwoFactorState;
    googleEnabled: boolean;
    googleConnected: boolean;
    sshKeys: SshKeyRow[];
    personalAccessTokens: PersonalAccessTokenRow[];
    newToken: string | null;
}

export default function Profile({
    twoFactor,
    sshKeys,
    personalAccessTokens,
    newToken,
    googleEnabled,
    googleConnected,
}: ProfileProps) {
    const { auth } = usePage<SharedProps>().props;
    const user = auth.user;

    if (!user) {
        return null;
    }

    if (twoFactor.required && !twoFactor.enabled) {
        return (
            <AppLayout
                title="Set up two-factor authentication"
                description="Your account needs an authenticator before you can access the workspace."
                actions={
                    <button
                        type="button"
                        className="text-sm text-muted hover:text-ink"
                        onClick={() => router.post('/logout')}
                    >
                        Sign out
                    </button>
                }
            >
                <TwoFactorSection twoFactor={twoFactor} />
            </AppLayout>
        );
    }

    return (
        <AppLayout
            title="Profile Settings"
            description="Manage your avatar, personal details, password, two-factor security, and Git credentials."
            breadcrumbs={[{ label: 'Dashboard', href: '/dashboard' }, { label: 'Profile Settings' }]}
        >
            <div className="flex flex-col gap-10">
                <ProfileSection user={user} />
                <PasswordSection />
                <TwoFactorSection twoFactor={twoFactor} />
                {(googleEnabled || googleConnected) && (
                    <GoogleConnection enabled={googleEnabled} connected={googleConnected} />
                )}
                <SshKeysSection sshKeys={sshKeys} />
                <PersonalAccessTokensSection tokens={personalAccessTokens} newToken={newToken} />
                <DeleteAccountSection />
            </div>
        </AppLayout>
    );
}

function GoogleConnection({ enabled, connected }: { enabled: boolean; connected: boolean }) {
    const form = useForm({});
    return (
        <section className="grid gap-6 md:grid-cols-3">
            <div>
                <h2 className="text-base font-medium text-ink">Connected sign-in methods</h2>
                <p className="mt-1 text-sm text-muted">Manage the accounts you use to sign in.</p>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl bg-surface p-6 md:col-span-2">
                <div>
                    <h3 className="text-sm font-medium text-ink">Google</h3>
                    <p className="mt-1 text-sm text-muted">
                        {connected
                            ? enabled
                                ? 'Connected to your DevOption account.'
                                : 'Connected, but Google sign-in is disabled by an administrator.'
                            : 'Connect a Google account with the same verified email address.'}
                    </p>
                </div>
                <button
                    type="button"
                    className="rounded-lg bg-subtle px-3.5 py-2 text-sm font-medium text-ink hover:bg-ink/10 disabled:opacity-50"
                    disabled={form.processing}
                    onClick={() =>
                        connected ? form.delete('/settings/auth/google') : form.post('/settings/auth/google')
                    }
                >
                    {connected ? 'Disconnect Google' : 'Connect Google'}
                </button>
            </div>
        </section>
    );
}

function ProfileSection({ user }: { user: AuthUser }) {
    const inputRef = useRef<HTMLInputElement>(null);
    const [previewUrl, setPreviewUrl] = useState<string | null>(null);
    const [uploading, setUploading] = useState(false);
    const [removing, setRemoving] = useState(false);
    const [avatarError, setAvatarError] = useState<string | null>(null);

    const { data, setData, patch, processing, errors, isDirty } = useForm({
        first_name: user.first_name,
        last_name: user.last_name,
        email: user.email,
    });

    useEffect(() => {
        return () => {
            if (previewUrl) {
                URL.revokeObjectURL(previewUrl);
            }
        };
    }, [previewUrl]);

    function handleFileChange(event: ChangeEvent<HTMLInputElement>) {
        const file = event.target.files?.[0];
        if (!file) {
            return;
        }

        const nextPreview = URL.createObjectURL(file);
        setPreviewUrl(nextPreview);
        setAvatarError(null);
        setUploading(true);

        router.post(
            '/settings/avatar',
            { avatar: file },
            {
                forceFormData: true,
                preserveScroll: true,
                onError: (uploadErrors) => {
                    setAvatarError(uploadErrors.avatar ?? 'Could not upload avatar.');
                    setPreviewUrl(null);
                },
                onSuccess: () => {
                    setPreviewUrl(null);
                },
                onFinish: () => {
                    setUploading(false);
                    if (inputRef.current) {
                        inputRef.current.value = '';
                    }
                },
            },
        );
    }

    function handleRemoveAvatar() {
        setAvatarError(null);
        setRemoving(true);

        router.delete('/settings/avatar', {
            preserveScroll: true,
            onFinish: () => setRemoving(false),
        });
    }

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        patch('/settings/profile', { preserveScroll: true });
    }

    return (
        <section className="grid gap-6 md:grid-cols-3">
            <div>
                <h2 className="text-base font-medium text-ink">Profile information</h2>
                <p className="mt-1 text-sm text-muted">
                    Update your photo, name, and the email address used to sign in.
                </p>
            </div>

            <div className="rounded-xl bg-surface p-6 md:col-span-2">
                <div className="mb-6 flex flex-wrap items-center justify-between gap-4 rounded-lg bg-canvas/45 p-4">
                    <div className="flex items-center gap-4">
                        <Avatar user={user} src={previewUrl ?? user.avatar_url} size="lg" />
                        <div>
                            <p className="text-sm font-medium text-ink">{user.name}</p>
                            <p className="text-xs text-muted">PNG, JPG, GIF, or WebP up to 2 MB.</p>
                            {avatarError && <p className="mt-1 text-xs text-danger">{avatarError}</p>}
                        </div>
                    </div>

                    <div className="flex items-center gap-2">
                        <input
                            ref={inputRef}
                            type="file"
                            accept="image/png,image/jpeg,image/webp,image/gif"
                            onChange={handleFileChange}
                            className="hidden"
                        />
                        <button
                            type="button"
                            disabled={uploading || removing}
                            onClick={() => inputRef.current?.click()}
                            className="rounded-lg bg-brand px-3.5 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover disabled:opacity-50"
                        >
                            {uploading ? 'Uploading...' : 'Upload photo'}
                        </button>

                        {user.avatar_url && (
                            <button
                                type="button"
                                disabled={uploading || removing}
                                onClick={handleRemoveAvatar}
                                className="rounded-lg px-3 py-2 text-sm font-medium text-muted transition hover:bg-ink/6 hover:text-ink disabled:opacity-50"
                            >
                                {removing ? 'Removing...' : 'Remove'}
                            </button>
                        )}
                    </div>
                </div>

                <form onSubmit={submit} className="flex flex-col gap-4">
                    <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="profile_first_name" className="text-sm font-medium text-ink">
                                First name
                            </label>
                            <input
                                id="profile_first_name"
                                type="text"
                                name="first_name"
                                autoComplete="given-name"
                                required
                                value={data.first_name}
                                onChange={(event) => setData('first_name', event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {errors.first_name && <p className="text-xs text-danger">{errors.first_name}</p>}
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="profile_last_name" className="text-sm font-medium text-ink">
                                Last name
                            </label>
                            <input
                                id="profile_last_name"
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
                        <label htmlFor="profile_email" className="text-sm font-medium text-ink">
                            Email
                        </label>
                        <input
                            id="profile_email"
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

                    <div className="mt-1 flex justify-end">
                        <button
                            type="submit"
                            disabled={processing || !isDirty}
                            className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover disabled:opacity-50"
                        >
                            {processing ? 'Saving...' : 'Save changes'}
                        </button>
                    </div>
                </form>
            </div>
        </section>
    );
}

function PasswordSection() {
    const { data, setData, put, processing, errors, reset } = useForm({
        current_password: '',
        password: '',
        password_confirmation: '',
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        put('/settings/password', {
            preserveScroll: true,
            onSuccess: () => reset(),
            onError: () => reset('current_password', 'password', 'password_confirmation'),
        });
    }

    return (
        <section className="grid gap-6 md:grid-cols-3">
            <div>
                <h2 className="text-base font-medium text-ink">Update password</h2>
                <p className="mt-1 text-sm text-muted">
                    Use a strong, unique password. Updating it will sign out your other active sessions.
                </p>
            </div>

            <form onSubmit={submit} className="flex flex-col gap-4 rounded-xl bg-surface p-6 md:col-span-2">
                <div className="flex flex-col gap-1.5">
                    <label htmlFor="current_password" className="text-sm font-medium text-ink">
                        Current password
                    </label>
                    <input
                        id="current_password"
                        type="password"
                        name="current_password"
                        autoComplete="current-password"
                        required
                        value={data.current_password}
                        onChange={(event) => setData('current_password', event.target.value)}
                        className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                    />
                    {errors.current_password && <p className="text-xs text-danger">{errors.current_password}</p>}
                </div>

                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                    <div className="flex flex-col gap-1.5">
                        <label htmlFor="new_password" className="text-sm font-medium text-ink">
                            New password
                        </label>
                        <input
                            id="new_password"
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
                        <label htmlFor="new_password_confirmation" className="text-sm font-medium text-ink">
                            Confirm new password
                        </label>
                        <input
                            id="new_password_confirmation"
                            type="password"
                            name="password_confirmation"
                            autoComplete="new-password"
                            required
                            value={data.password_confirmation}
                            onChange={(event) => setData('password_confirmation', event.target.value)}
                            className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                        />
                    </div>
                </div>

                <div className="mt-1 flex justify-end">
                    <button
                        type="submit"
                        disabled={processing}
                        className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover disabled:opacity-50"
                    >
                        {processing ? 'Updating...' : 'Update password'}
                    </button>
                </div>
            </form>
        </section>
    );
}

function TwoFactorSection({ twoFactor }: { twoFactor: TwoFactorState }) {
    const [activeAction, setActiveAction] = useState<'enable' | 'regenerate' | 'disable' | null>(null);
    const [copiedSecret, setCopiedSecret] = useState(false);
    const [copiedCodes, setCopiedCodes] = useState(false);

    const passwordForm = useForm({ password: '' });
    const confirmForm = useForm({ code: '' });

    function startAction(action: 'enable' | 'regenerate' | 'disable') {
        setActiveAction(action);
        passwordForm.reset();
        passwordForm.clearErrors();
    }

    function cancelAction() {
        setActiveAction(null);
        passwordForm.reset();
        passwordForm.clearErrors();
    }

    function submitPasswordAction(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        const options = {
            preserveScroll: true,
            onSuccess: () => {
                setActiveAction(null);
                passwordForm.reset();
            },
            onError: () => passwordForm.reset('password'),
        };

        if (activeAction === 'enable') {
            passwordForm.post('/settings/two-factor', options);
        } else if (activeAction === 'regenerate') {
            passwordForm.post('/settings/two-factor/recovery-codes', options);
        } else if (activeAction === 'disable') {
            passwordForm.delete('/settings/two-factor', options);
        }
    }

    function submitConfirmation(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        confirmForm.post('/settings/two-factor/confirm', {
            preserveScroll: true,
            onSuccess: () => confirmForm.reset(),
            onError: () => confirmForm.reset('code'),
        });
    }

    function cancelPendingSetup() {
        router.delete('/settings/two-factor/confirm', { preserveScroll: true });
    }

    function copyText(value: string, onCopied: (copied: boolean) => void) {
        void navigator.clipboard?.writeText(value).then(() => {
            onCopied(true);
            window.setTimeout(() => onCopied(false), 2000);
        });
    }

    return (
        <section id="two-factor" className="grid scroll-mt-24 gap-6 md:grid-cols-3">
            <div>
                <div className="flex items-center gap-2.5">
                    <h2 className="text-base font-medium text-ink">Two-factor authentication</h2>
                    {twoFactor.enabled && (
                        <span className="rounded-full bg-success-bg px-2.5 py-0.5 text-xs font-medium text-success-text">
                            Enabled
                        </span>
                    )}
                </div>
                {twoFactor.required && (
                    <p className="mt-1 text-sm font-medium text-warning-text">Required for your account</p>
                )}
                <p className="mt-1 text-sm text-muted">
                    Add an extra layer of security using an authenticator app like Apple Passwords, 1Password, or Authy.
                </p>
            </div>

            <div className="rounded-xl bg-surface p-6 md:col-span-2">
                {twoFactor.pending && twoFactor.qrCode && twoFactor.secretKey ? (
                    <div className="flex flex-col gap-6">
                        <div className="flex flex-wrap items-start gap-6">
                            <div className="shrink-0 rounded-xl bg-white p-3">
                                <img
                                    src={twoFactor.qrCode}
                                    alt="Two-factor authentication QR code"
                                    className="size-40"
                                />
                            </div>

                            <div className="flex min-w-0 flex-1 flex-col gap-3">
                                <div>
                                    <p className="text-sm font-medium text-ink">Scan this QR code</p>
                                    <p className="mt-0.5 text-sm text-muted">
                                        Scan the code with your authenticator app, or enter the setup key manually, then
                                        enter the 6-digit code below to finish enabling 2FA.
                                    </p>
                                </div>

                                <div className="flex flex-wrap items-center gap-2 rounded-lg bg-canvas/50 px-3.5 py-2.5">
                                    <code className="break-all font-mono text-xs text-ink">{twoFactor.secretKey}</code>
                                    <button
                                        type="button"
                                        onClick={() => copyText(twoFactor.secretKey ?? '', setCopiedSecret)}
                                        className="ml-auto shrink-0 rounded-md px-2 py-1 text-xs font-medium text-brand transition hover:bg-brand-subtle/60"
                                    >
                                        {copiedSecret ? 'Copied' : 'Copy key'}
                                    </button>
                                </div>
                            </div>
                        </div>

                        <form onSubmit={submitConfirmation} className="flex flex-col gap-4">
                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="two_factor_code" className="text-sm font-medium text-ink">
                                    Verification code
                                </label>
                                <input
                                    id="two_factor_code"
                                    type="text"
                                    name="code"
                                    inputMode="numeric"
                                    autoComplete="one-time-code"
                                    placeholder="000000"
                                    required
                                    value={confirmForm.data.code}
                                    onChange={(event) => confirmForm.setData('code', event.target.value)}
                                    className="w-full max-w-xs rounded-lg border border-transparent bg-input px-4 py-3 font-mono text-base tracking-widest text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {confirmForm.errors.code && (
                                    <p className="text-xs text-danger">{confirmForm.errors.code}</p>
                                )}
                            </div>

                            <div className="flex items-center justify-end gap-2.5">
                                <button
                                    type="button"
                                    onClick={cancelPendingSetup}
                                    className="rounded-lg px-3.5 py-2 text-sm font-medium text-muted transition hover:bg-ink/6 hover:text-ink"
                                >
                                    Cancel
                                </button>
                                <button
                                    type="submit"
                                    disabled={confirmForm.processing}
                                    className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover disabled:opacity-50"
                                >
                                    {confirmForm.processing ? 'Confirming...' : 'Confirm & enable'}
                                </button>
                            </div>
                        </form>
                    </div>
                ) : twoFactor.enabled ? (
                    <div className="flex flex-col gap-5">
                        {twoFactor.recoveryCodes && twoFactor.recoveryCodes.length > 0 && (
                            <div className="rounded-lg bg-canvas/50 p-4">
                                <div className="mb-3 flex items-center justify-between gap-3">
                                    <div>
                                        <p className="text-sm font-medium text-ink">Save your recovery codes</p>
                                        <p className="text-xs text-muted">
                                            Store these in a secure password manager. Each code can only be used once
                                            and won&apos;t be shown again.
                                        </p>
                                    </div>
                                    <button
                                        type="button"
                                        onClick={() =>
                                            copyText((twoFactor.recoveryCodes ?? []).join('\n'), setCopiedCodes)
                                        }
                                        className="shrink-0 rounded-lg bg-surface px-3 py-1.5 text-xs font-medium text-brand transition hover:bg-brand-subtle/60"
                                    >
                                        {copiedCodes ? 'Copied' : 'Copy all'}
                                    </button>
                                </div>

                                <div className="grid grid-cols-2 gap-2 font-mono text-xs text-ink sm:grid-cols-4">
                                    {twoFactor.recoveryCodes.map((code) => (
                                        <code key={code} className="rounded-md bg-surface px-2.5 py-1.5 text-center">
                                            {code}
                                        </code>
                                    ))}
                                </div>
                            </div>
                        )}

                        {activeAction === null ? (
                            <div className="flex flex-wrap items-center justify-between gap-4">
                                <p className="text-sm text-muted">
                                    Two-factor authentication is active. You have{' '}
                                    <span className="font-medium text-ink">{twoFactor.recoveryCodesRemaining}</span>{' '}
                                    unused recovery {twoFactor.recoveryCodesRemaining === 1 ? 'code' : 'codes'}.
                                </p>

                                <div className="flex items-center gap-2.5">
                                    <button
                                        type="button"
                                        onClick={() => startAction('regenerate')}
                                        className="rounded-lg bg-canvas/60 px-3.5 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                                    >
                                        Regenerate recovery codes
                                    </button>
                                    {!twoFactor.required && (
                                        <button
                                            type="button"
                                            onClick={() => startAction('disable')}
                                            className="rounded-lg bg-danger/12 px-3.5 py-2 text-sm font-medium text-danger transition hover:bg-danger/20"
                                        >
                                            Disable
                                        </button>
                                    )}
                                </div>
                            </div>
                        ) : (
                            <form onSubmit={submitPasswordAction} className="flex flex-col gap-4">
                                <p className="text-sm text-muted">
                                    {activeAction === 'disable'
                                        ? 'Enter your current password to disable two-factor authentication.'
                                        : 'Enter your current password to generate a new set of recovery codes (existing codes will stop working).'}
                                </p>

                                <div className="flex flex-col gap-1.5">
                                    <label htmlFor="two_factor_password" className="text-sm font-medium text-ink">
                                        Current password
                                    </label>
                                    <input
                                        id="two_factor_password"
                                        type="password"
                                        name="password"
                                        autoComplete="current-password"
                                        required
                                        autoFocus
                                        value={passwordForm.data.password}
                                        onChange={(event) => passwordForm.setData('password', event.target.value)}
                                        className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                    />
                                    {passwordForm.errors.password && (
                                        <p className="text-xs text-danger">{passwordForm.errors.password}</p>
                                    )}
                                </div>

                                <div className="flex items-center justify-end gap-2.5">
                                    <button
                                        type="button"
                                        onClick={cancelAction}
                                        className="rounded-lg px-3.5 py-2 text-sm font-medium text-muted transition hover:bg-ink/6 hover:text-ink"
                                    >
                                        Cancel
                                    </button>
                                    <button
                                        type="submit"
                                        disabled={passwordForm.processing}
                                        className={`rounded-lg px-4 py-2 text-sm font-medium transition disabled:opacity-50 ${
                                            activeAction === 'disable'
                                                ? 'bg-nord-11 text-white hover:opacity-90'
                                                : 'bg-brand text-brand-foreground hover:bg-brand-hover'
                                        }`}
                                    >
                                        {passwordForm.processing
                                            ? 'Confirming...'
                                            : activeAction === 'disable'
                                              ? 'Disable two-factor'
                                              : 'Regenerate codes'}
                                    </button>
                                </div>
                            </form>
                        )}
                    </div>
                ) : activeAction === 'enable' ? (
                    <form onSubmit={submitPasswordAction} className="flex flex-col gap-4">
                        <p className="text-sm text-muted">
                            Confirm your current password to generate your authenticator QR code.
                        </p>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="enable_two_factor_password" className="text-sm font-medium text-ink">
                                Current password
                            </label>
                            <input
                                id="enable_two_factor_password"
                                type="password"
                                name="password"
                                autoComplete="current-password"
                                required
                                autoFocus
                                value={passwordForm.data.password}
                                onChange={(event) => passwordForm.setData('password', event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {passwordForm.errors.password && (
                                <p className="text-xs text-danger">{passwordForm.errors.password}</p>
                            )}
                        </div>

                        <div className="flex items-center justify-end gap-2.5">
                            <button
                                type="button"
                                onClick={cancelAction}
                                className="rounded-lg px-3.5 py-2 text-sm font-medium text-muted transition hover:bg-ink/6 hover:text-ink"
                            >
                                Cancel
                            </button>
                            <button
                                type="submit"
                                disabled={passwordForm.processing}
                                className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover disabled:opacity-50"
                            >
                                {passwordForm.processing ? 'Starting setup...' : 'Continue'}
                            </button>
                        </div>
                    </form>
                ) : (
                    <div className="flex flex-wrap items-center justify-between gap-4">
                        <p className="text-sm text-muted">
                            When enabled, you&apos;ll be prompted for a 6-digit code from your authenticator app when
                            signing in.
                        </p>
                        <button
                            type="button"
                            onClick={() => startAction('enable')}
                            className="shrink-0 rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                        >
                            Enable two-factor
                        </button>
                    </div>
                )}
            </div>
        </section>
    );
}

function DeleteAccountSection() {
    const [confirming, setConfirming] = useState(false);
    const {
        data,
        setData,
        delete: destroy,
        processing,
        errors,
        reset,
    } = useForm({
        password: '',
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        destroy('/settings/profile', {
            onError: () => reset('password'),
        });
    }

    return (
        <section className="grid gap-6 md:grid-cols-3">
            <div>
                <h2 className="text-base font-medium text-ink">Delete account</h2>
                <p className="mt-1 text-sm text-muted">
                    Permanently remove your account and profile data. This action cannot be undone.
                </p>
            </div>

            <div className="rounded-xl bg-surface p-6 md:col-span-2">
                {!confirming ? (
                    <div className="flex flex-wrap items-center justify-between gap-4">
                        <p className="text-sm text-muted">
                            Once deleted, your session ends immediately and cannot be recovered.
                        </p>
                        <button
                            type="button"
                            onClick={() => setConfirming(true)}
                            className="shrink-0 rounded-lg bg-danger/12 px-3.5 py-2 text-sm font-medium text-danger transition hover:bg-danger/20"
                        >
                            Delete account
                        </button>
                    </div>
                ) : (
                    <form onSubmit={submit} className="flex flex-col gap-4">
                        <p className="text-sm text-muted">
                            Enter your current password to permanently delete your account.
                        </p>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="delete_password" className="text-sm font-medium text-ink">
                                Current password
                            </label>
                            <input
                                id="delete_password"
                                type="password"
                                name="password"
                                autoComplete="current-password"
                                required
                                autoFocus
                                value={data.password}
                                onChange={(event) => setData('password', event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-danger focus:ring-2 focus:ring-danger/25"
                            />
                            {errors.password && <p className="text-xs text-danger">{errors.password}</p>}
                        </div>

                        <div className="flex items-center justify-end gap-2.5">
                            <button
                                type="button"
                                onClick={() => {
                                    setConfirming(false);
                                    reset('password');
                                }}
                                className="rounded-lg px-3.5 py-2 text-sm font-medium text-muted transition hover:bg-ink/6 hover:text-ink"
                            >
                                Cancel
                            </button>
                            <button
                                type="submit"
                                disabled={processing}
                                className="rounded-lg bg-nord-11 px-4 py-2 text-sm font-medium text-white transition hover:opacity-90 disabled:opacity-50"
                            >
                                {processing ? 'Deleting...' : 'Confirm deletion'}
                            </button>
                        </div>
                    </form>
                )}
            </div>
        </section>
    );
}
