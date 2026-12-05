import { router, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AppSelect } from '../AppSelect';
import { formatAdminDate } from '../admin/types';

export interface SshKeyRow {
    id: number;
    title: string;
    algorithm: string;
    fingerprint: string;
    lastUsedAt: string | null;
    createdAt: string;
}

export interface PersonalAccessTokenRow {
    id: number;
    name: string;
    tokenPrefix: string;
    scopes: string[];
    expired: boolean;
    expiresAt: string | null;
    lastUsedAt: string | null;
    createdAt: string;
}

export function SshKeysSection({ sshKeys }: { sshKeys: SshKeyRow[] }) {
    const form = useForm({
        title: '',
        public_key: '',
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.post('/settings/ssh-keys', {
            preserveScroll: true,
            onSuccess: () => form.reset(),
        });
    }

    function removeKey(key: SshKeyRow) {
        router.delete(`/settings/ssh-keys/${key.id}`, {
            preserveScroll: true,
        });
    }

    return (
        <section id="ssh-keys" className="grid gap-6 md:grid-cols-3">
            <div>
                <h2 className="text-base font-medium text-ink">SSH keys</h2>
                <p className="mt-1 text-sm text-muted">
                    Add your OpenSSH public keys to clone and push repositories over SSH without entering a password.
                </p>
            </div>

            <div className="space-y-4 md:col-span-2">
                <div className="rounded-xl bg-surface p-6">
                    <h3 className="text-sm font-semibold text-ink">Add an SSH key</h3>
                    <p className="mt-0.5 text-xs text-muted">
                        Paste the contents of <span className="font-mono text-ink">~/.ssh/id_ed25519.pub</span> or{' '}
                        <span className="font-mono text-ink">~/.ssh/id_rsa.pub</span>.
                    </p>

                    <form onSubmit={submit} className="mt-4 space-y-4">
                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="ssh_key_title" className="text-sm font-medium text-ink">
                                Title
                            </label>
                            <input
                                id="ssh_key_title"
                                type="text"
                                required
                                placeholder="MacBook Pro"
                                value={form.data.title}
                                onChange={(event) => form.setData('title', event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {form.errors.title && <p className="text-xs text-danger">{form.errors.title}</p>}
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="ssh_public_key" className="text-sm font-medium text-ink">
                                Public key
                            </label>
                            <textarea
                                id="ssh_public_key"
                                rows={3}
                                required
                                placeholder="ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA..."
                                value={form.data.public_key}
                                onChange={(event) => form.setData('public_key', event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 font-mono text-sm text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {form.errors.public_key && <p className="text-xs text-danger">{form.errors.public_key}</p>}
                        </div>

                        <div>
                            <button
                                type="submit"
                                disabled={form.processing}
                                className="rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover disabled:opacity-50"
                            >
                                {form.processing ? 'Adding...' : 'Add SSH key'}
                            </button>
                        </div>
                    </form>
                </div>

                <div className="rounded-xl bg-surface p-6">
                    <h3 className="text-sm font-semibold text-ink">Registered SSH keys ({sshKeys.length})</h3>

                    {sshKeys.length === 0 ? (
                        <p className="mt-2 text-xs text-muted">No SSH keys registered yet.</p>
                    ) : (
                        <div className="mt-4 divide-y divide-line">
                            {sshKeys.map((key) => (
                                <div
                                    key={key.id}
                                    className="flex flex-wrap items-center justify-between gap-4 py-3.5 first:pt-0 last:pb-0"
                                >
                                    <div className="min-w-0">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <p className="text-sm font-medium text-ink">{key.title}</p>
                                            <span className="rounded-md bg-subtle px-2 py-0.5 font-mono text-[11px] text-muted">
                                                {key.algorithm}
                                            </span>
                                        </div>
                                        <p className="mt-1 truncate font-mono text-xs text-muted">{key.fingerprint}</p>
                                        <p className="mt-0.5 text-xs text-muted">
                                            Added {formatAdminDate(key.createdAt)}
                                            {key.lastUsedAt
                                                ? ` · Last used ${formatAdminDate(key.lastUsedAt)}`
                                                : ' · Never used'}
                                        </p>
                                    </div>

                                    <button
                                        type="button"
                                        onClick={() => removeKey(key)}
                                        className="rounded-lg bg-danger/12 px-3 py-2 text-xs font-medium text-danger transition hover:bg-danger/20"
                                    >
                                        Remove
                                    </button>
                                </div>
                            ))}
                        </div>
                    )}
                </div>
            </div>
        </section>
    );
}

export function PersonalAccessTokensSection({
    tokens,
    newToken,
}: {
    tokens: PersonalAccessTokenRow[];
    newToken: string | null;
}) {
    const [copied, setCopied] = useState(false);

    const form = useForm({
        name: '',
        access: 'write' as 'read' | 'write' | 'cargo_read',
        expires_in_days: '90',
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.transform((data) => ({
            name: data.name,
            access: data.access,
            expires_in_days: data.expires_in_days ? Number(data.expires_in_days) : null,
        }));
        form.post('/settings/tokens', {
            preserveScroll: true,
            onSuccess: () => form.reset('name'),
        });
    }

    function copyToken() {
        if (!newToken) {
            return;
        }
        void navigator.clipboard?.writeText(newToken);
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
    }

    function revokeToken(token: PersonalAccessTokenRow) {
        router.delete(`/settings/tokens/${token.id}`, {
            preserveScroll: true,
        });
    }

    return (
        <section id="tokens" className="grid gap-6 md:grid-cols-3">
            <div>
                <h2 className="text-base font-medium text-ink">Personal access tokens</h2>
                <p className="mt-1 text-sm text-muted">
                    Create tokens for Git over HTTPS or read-only access to the Cargo registry.
                </p>
            </div>

            <div className="space-y-4 md:col-span-2">
                {newToken && (
                    <div className="rounded-xl bg-success-bg p-5 text-success-text">
                        <p className="text-sm font-semibold">Copy your new personal access token now</p>
                        <p className="mt-1 text-xs opacity-90">
                            For security, this token is shown only once and cannot be retrieved again.
                        </p>
                        <div className="mt-3 flex flex-wrap items-center gap-2 rounded-lg bg-canvas/85 p-2.5">
                            <code className="min-w-0 flex-1 overflow-x-auto font-mono text-xs text-ink">
                                {newToken}
                            </code>
                            <button
                                type="button"
                                onClick={copyToken}
                                className="shrink-0 rounded-lg bg-brand px-3 py-1.5 text-xs font-medium text-brand-foreground transition hover:bg-brand-hover"
                            >
                                {copied ? 'Copied' : 'Copy token'}
                            </button>
                        </div>
                    </div>
                )}

                <div className="rounded-xl bg-surface p-6">
                    <h3 className="text-sm font-semibold text-ink">Generate a new token</h3>
                    <p className="mt-0.5 text-xs text-muted">
                        Choose a descriptive name, repository access level, and optional expiration.
                    </p>

                    <form onSubmit={submit} className="mt-4 space-y-4">
                        <div className="grid gap-4 sm:grid-cols-3">
                            <div className="flex flex-col gap-1.5 sm:col-span-1">
                                <label htmlFor="token_name" className="text-sm font-medium text-ink">
                                    Token name
                                </label>
                                <input
                                    id="token_name"
                                    type="text"
                                    required
                                    placeholder="Local CLI"
                                    value={form.data.name}
                                    onChange={(event) => form.setData('name', event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {form.errors.name && <p className="text-xs text-danger">{form.errors.name}</p>}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="token_access" className="text-sm font-medium text-ink">
                                    Git scope
                                </label>
                                <AppSelect
                                    id="token_access"
                                    value={form.data.access}
                                    options={[
                                        { value: 'write', label: 'Read & write repositories' },
                                        { value: 'read', label: 'Read-only repositories' },
                                        { value: 'cargo_read', label: 'Read Cargo packages' },
                                    ]}
                                    onValueChange={(access) => form.setData('access', access)}
                                    className="w-full"
                                />
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="token_expiry" className="text-sm font-medium text-ink">
                                    Expiration
                                </label>
                                <AppSelect
                                    id="token_expiry"
                                    value={form.data.expires_in_days}
                                    options={[
                                        { value: '30', label: '30 days' },
                                        { value: '90', label: '90 days' },
                                        { value: '365', label: '1 year' },
                                        { value: '', label: 'No expiration' },
                                    ]}
                                    onValueChange={(days) => form.setData('expires_in_days', days)}
                                    className="w-full"
                                />
                            </div>
                        </div>

                        <div>
                            <button
                                type="submit"
                                disabled={form.processing}
                                className="rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover disabled:opacity-50"
                            >
                                {form.processing ? 'Generating...' : 'Generate token'}
                            </button>
                        </div>
                    </form>
                </div>

                <div className="rounded-xl bg-surface p-6">
                    <h3 className="text-sm font-semibold text-ink">Active tokens ({tokens.length})</h3>

                    {tokens.length === 0 ? (
                        <p className="mt-2 text-xs text-muted">No personal access tokens created yet.</p>
                    ) : (
                        <div className="mt-4 divide-y divide-line">
                            {tokens.map((token) => (
                                <div
                                    key={token.id}
                                    className="flex flex-wrap items-center justify-between gap-4 py-3.5 first:pt-0 last:pb-0"
                                >
                                    <div className="min-w-0">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <p className="text-sm font-medium text-ink">{token.name}</p>
                                            <span className="rounded-md bg-subtle px-2 py-0.5 font-mono text-[11px] text-muted">
                                                {token.tokenPrefix}...
                                            </span>
                                            {token.expired && (
                                                <span className="rounded-full bg-warning-bg px-2 py-0.5 text-[11px] font-medium text-warning-text">
                                                    Expired
                                                </span>
                                            )}
                                        </div>

                                        <div className="mt-1 flex flex-wrap items-center gap-1.5">
                                            {token.scopes.map((scope) => (
                                                <span
                                                    key={scope}
                                                    className="rounded-md bg-canvas px-2 py-0.5 text-[11px] text-muted"
                                                >
                                                    {scope}
                                                </span>
                                            ))}
                                        </div>

                                        <p className="mt-1 text-xs text-muted">
                                            Created {formatAdminDate(token.createdAt)}
                                            {token.expiresAt ? ` · Expires ${formatAdminDate(token.expiresAt)}` : ''}
                                            {token.lastUsedAt
                                                ? ` · Last used ${formatAdminDate(token.lastUsedAt)}`
                                                : ' · Never used'}
                                        </p>
                                    </div>

                                    <button
                                        type="button"
                                        onClick={() => revokeToken(token)}
                                        className="rounded-lg bg-danger/12 px-3 py-2 text-xs font-medium text-danger transition hover:bg-danger/20"
                                    >
                                        Revoke
                                    </button>
                                </div>
                            ))}
                        </div>
                    )}
                </div>
            </div>
        </section>
    );
}
