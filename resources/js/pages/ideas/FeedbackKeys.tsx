import { Link, router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { formatAdminDate } from '../../components/admin/types';
import { AppLayout } from '../../layouts/AppLayout';
import { FieldError } from './IdeaForm';
import { field, primaryButton, secondaryButton } from './shared';

interface Key {
    id: number;
    name: string;
    prefix: string;
    expiresAt: string;
    revoked: boolean;
    active: boolean;
}

export default function FeedbackKeys({
    projectId,
    projectName,
    projectUrl,
    intakeUrl,
    keys,
}: {
    projectId: number;
    projectName: string;
    projectUrl: string;
    intakeUrl: string;
    keys: Key[];
}) {
    const page = usePage();
    const token = typeof page.flash.feedbackKey === 'string' ? page.flash.feedbackKey : null;
    const [copied, setCopied] = useState(false);
    const [confirm, setConfirm] = useState<number | null>(null);
    const form = useForm({ name: '', expires_in_days: '90' });
    const url = '/ideas/feedback-keys/' + projectId;

    return (
        <AppLayout
            title="Feedback keys"
            description="Receive feedback from this product without granting access to its Ideas inbox."
            breadcrumbs={[
                { label: 'Dashboard', href: '/dashboard' },
                { label: projectName, href: projectUrl },
                { label: 'Ideas', href: '/ideas?project=' + projectId },
                { label: 'Feedback keys' },
            ]}
        >
            <div className="max-w-4xl space-y-4">
                {token && (
                    <section aria-label="New feedback key" className="space-y-2 rounded-xl bg-success-bg p-4">
                        <h2 className="font-semibold text-success-text">Copy your new feedback key</h2>
                        <p className="text-sm text-muted">
                            This key is shown once. Keep it in your product’s server-side environment.
                        </p>
                        <div className="flex flex-wrap items-center gap-2">
                            <code className="max-w-full overflow-x-auto rounded-lg bg-canvas px-3 py-2 text-xs">
                                {token}
                            </code>
                            <button
                                type="button"
                                className={secondaryButton}
                                onClick={() => {
                                    void navigator.clipboard
                                        .writeText(token)
                                        .then(() => setCopied(true))
                                        .catch(() => setCopied(false));
                                }}
                            >
                                {copied ? 'Copied' : 'Copy key'}
                            </button>
                        </div>
                    </section>
                )}
                <section className="space-y-3 rounded-xl bg-surface p-5">
                    <h2 className="font-semibold">Create a key</h2>
                    <form
                        onSubmit={(event) => {
                            event.preventDefault();
                            setCopied(false);
                            form.transform((values) => ({
                                ...values,
                                expires_in_days: values.expires_in_days ? Number(values.expires_in_days) : null,
                            }));
                            form.post(url, { preserveScroll: true, onSuccess: () => form.reset('name') });
                        }}
                        className="space-y-3"
                    >
                        <div className="grid gap-3 sm:grid-cols-[2fr_1fr]">
                            <div className="space-y-1.5">
                                <label htmlFor="feedback-key-name" className="block text-sm font-medium">
                                    Key name
                                </label>
                                <input
                                    id="feedback-key-name"
                                    required
                                    maxLength={80}
                                    className={field}
                                    value={form.data.name}
                                    placeholder="Production feedback"
                                    onChange={(event) => form.setData('name', event.target.value)}
                                />
                                <FieldError value={form.errors.name} />
                            </div>
                            <div className="space-y-1.5">
                                <label htmlFor="feedback-key-expiry" className="block text-sm font-medium">
                                    Expires after (days)
                                </label>
                                <input
                                    id="feedback-key-expiry"
                                    type="number"
                                    min={1}
                                    max={365}
                                    className={field}
                                    value={form.data.expires_in_days}
                                    onChange={(event) => form.setData('expires_in_days', event.target.value)}
                                />
                                <FieldError value={form.errors.expires_in_days} />
                            </div>
                        </div>
                        <button type="submit" className={primaryButton} disabled={form.processing}>
                            Create feedback key
                        </button>
                    </form>
                </section>
                <section className="space-y-2 rounded-xl bg-surface p-5">
                    <h2 className="font-semibold">Project keys</h2>
                    {!keys.length ? (
                        <p className="text-sm text-muted">No feedback keys have been created.</p>
                    ) : (
                        <ul className="space-y-2">
                            {keys.map((key) => (
                                <li
                                    key={key.id}
                                    className="flex flex-wrap items-center justify-between gap-3 rounded-lg bg-canvas/60 p-3"
                                >
                                    <div className="min-w-0">
                                        <p className="text-sm font-medium wrap-anywhere">{key.name}</p>
                                        <p className="text-xs text-muted">
                                            <code>{key.prefix}…</code> ·{' '}
                                            {key.revoked
                                                ? 'Revoked'
                                                : key.active
                                                  ? 'Expires ' + formatAdminDate(key.expiresAt)
                                                  : 'Expired'}
                                        </p>
                                    </div>
                                    {key.active &&
                                        (confirm === key.id ? (
                                            <div className="flex flex-wrap gap-2">
                                                <button
                                                    type="button"
                                                    className={secondaryButton}
                                                    onClick={() => setConfirm(null)}
                                                >
                                                    Cancel
                                                </button>
                                                <button
                                                    type="button"
                                                    className={secondaryButton + ' text-danger'}
                                                    onClick={() =>
                                                        router.delete(url + '/' + key.id, {
                                                            preserveScroll: true,
                                                            onFinish: () => setConfirm(null),
                                                        })
                                                    }
                                                >
                                                    Confirm revoke
                                                </button>
                                            </div>
                                        ) : (
                                            <button
                                                type="button"
                                                className={secondaryButton}
                                                onClick={() => setConfirm(key.id)}
                                            >
                                                Revoke
                                            </button>
                                        ))}
                                </li>
                            ))}
                        </ul>
                    )}
                </section>
                <section className="space-y-2 rounded-xl bg-surface p-5">
                    <h2 className="font-semibold">Send product feedback</h2>
                    <p className="text-sm text-muted">
                        Have your product’s server submit a request. Don’t expose the key in a browser or mobile app.
                    </p>
                    <pre className="overflow-x-auto rounded-lg bg-canvas p-3 text-xs">
                        <code>{`curl '${intakeUrl}' \\\n  -H "Authorization: Bearer $DEVOPTION_FEEDBACK_KEY" \\\n  --json '{"title":"Improve search","kind":"feature","description":"Support exact matches."}'`}</code>
                    </pre>
                    <Link
                        href={'/ideas?project=' + projectId}
                        className="text-sm font-medium text-brand hover:underline"
                    >
                        Open project Ideas
                    </Link>
                </section>
            </div>
        </AppLayout>
    );
}
