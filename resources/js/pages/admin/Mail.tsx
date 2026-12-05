import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { AppSelect, type SelectOption } from '../../components/AppSelect';
import { AdminLayout } from '../../layouts/AdminLayout';

type Encryption = 'start_tls' | 'tls';
interface SmtpSettings {
    enabled: boolean;
    host: string;
    port: number;
    encryption: Encryption;
    username: string;
    sender_email: string;
    sender_name: string;
}

const encryptionOptions: SelectOption<Encryption>[] = [
    { value: 'start_tls', label: 'STARTTLS' },
    { value: 'tls', label: 'TLS (implicit)' },
];
const smtpFields = [
    { key: 'host', label: 'SMTP hostname', type: 'text', placeholder: 'smtp.example.com', max: 253 },
    { key: 'username', label: 'SMTP username', type: 'text', max: 255 },
    { key: 'smtp_password', label: 'SMTP password or token', type: 'password', max: 512 },
    { key: 'sender_email', label: 'From email address', type: 'email', max: 254 },
    { key: 'sender_name', label: 'From name', type: 'text', max: 120 },
] as const;

const inputClass =
    'w-full rounded-lg bg-input px-3.5 py-2.5 text-base text-ink outline-none focus:ring-2 focus:ring-brand/50';
const primaryButton =
    'rounded-lg bg-brand px-4 py-2.5 text-sm font-semibold text-brand-foreground hover:bg-brand-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand disabled:opacity-50';
const secondaryButton =
    'rounded-lg bg-subtle px-4 py-2.5 text-sm font-medium text-ink hover:bg-ink/10 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand disabled:opacity-50';

export default function Mail({
    configured,
    fallbackMailer,
    settings,
}: {
    configured: boolean;
    fallbackMailer: string;
    settings: SmtpSettings | null;
}) {
    const form = useForm({
        enabled: settings?.enabled ?? false,
        host: settings?.host ?? '',
        port: String(settings?.port ?? 587),
        encryption: settings?.encryption ?? 'start_tls',
        username: settings?.username ?? '',
        smtp_password: '',
        sender_email: settings?.sender_email ?? '',
        sender_name: settings?.sender_name ?? '',
    });
    const check = useForm({});

    function save(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.transform((data) => ({ ...data, port: Number(data.port) }));
        form.put('/admin/mail', {
            preserveScroll: true,
            onSuccess: (page) => {
                const saved = page.props.settings as SmtpSettings | null;
                if (saved) {
                    const values = { ...saved, port: String(saved.port), smtp_password: '' };
                    form.setDefaults(values);
                    form.setData(values);
                }
            },
            onError: () => form.setData('smtp_password', ''),
        });
    }

    function field(key: (typeof smtpFields)[number]['key']) {
        const spec = smtpFields.find((entry) => entry.key === key)!;
        const id = 'smtp-' + key;
        const isSecret = key === 'smtp_password';
        const error = form.errors[key];
        return (
            <div className="space-y-1.5">
                <label htmlFor={id} className="block text-sm font-medium text-ink">
                    {spec.label}
                </label>
                <input
                    id={id}
                    type={spec.type}
                    required={!isSecret || !configured}
                    maxLength={spec.max}
                    autoComplete={isSecret ? 'new-password' : 'off'}
                    placeholder={
                        isSecret && configured
                            ? 'Saved · leave blank to keep'
                            : 'placeholder' in spec
                              ? spec.placeholder
                              : undefined
                    }
                    spellCheck={false}
                    value={form.data[key]}
                    onChange={(event) => form.setData(key, event.target.value)}
                    aria-invalid={Boolean(error)}
                    aria-describedby={error ? id + '-error' : undefined}
                    className={inputClass}
                />
                {error && (
                    <p id={id + '-error'} role="alert" className="text-sm text-danger">
                        {error}
                    </p>
                )}
            </div>
        );
    }

    return (
        <AdminLayout
            title="System email"
            description="Configure email delivery for account setup, password resets, and other system messages."
            breadcrumbs={[{ label: 'Admin', href: '/admin' }, { label: 'System email' }]}
        >
            <div className="max-w-4xl space-y-5">
                <section className="space-y-5 rounded-xl bg-surface p-5 sm:p-6" aria-labelledby="smtp-heading">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <div>
                            <h2 id="smtp-heading" className="font-semibold text-ink">
                                SMTP provider
                            </h2>
                            <p className="mt-1 text-sm text-muted">
                                Use the connection details and approved sender from your email provider.
                            </p>
                        </div>
                        <span className="rounded-md bg-canvas px-2.5 py-1 text-xs text-muted">
                            {settings?.enabled ? 'SMTP enabled' : `Using ${fallbackMailer} mailer`}
                        </span>
                    </div>
                    <form className="space-y-5" onSubmit={save}>
                        <label className="flex items-center gap-2.5 text-sm font-medium text-ink">
                            <input
                                type="checkbox"
                                checked={form.data.enabled}
                                onChange={(event) => form.setData('enabled', event.target.checked)}
                                className="size-4 accent-brand"
                            />
                            Use SMTP for system email
                        </label>
                        <div className="grid gap-4 sm:grid-cols-3">
                            {field('host')}
                            <div className="space-y-1.5">
                                <label htmlFor="smtp-port" className="block text-sm font-medium text-ink">
                                    Port
                                </label>
                                <input
                                    id="smtp-port"
                                    type="number"
                                    min={1}
                                    max={65535}
                                    required
                                    value={form.data.port}
                                    onChange={(event) => form.setData('port', event.target.value)}
                                    className={inputClass}
                                />
                                {form.errors.port && (
                                    <p role="alert" className="text-sm text-danger">
                                        {form.errors.port}
                                    </p>
                                )}
                            </div>
                            <div className="space-y-1.5">
                                <label htmlFor="smtp-encryption" className="block text-sm font-medium text-ink">
                                    Encryption
                                </label>
                                <AppSelect
                                    id="smtp-encryption"
                                    value={form.data.encryption}
                                    options={encryptionOptions}
                                    onValueChange={(value) => {
                                        const defaultPort = form.data.encryption === 'tls' ? '465' : '587';
                                        form.setData((data) => ({
                                            ...data,
                                            encryption: value,
                                            port:
                                                data.port === defaultPort
                                                    ? value === 'tls'
                                                        ? '465'
                                                        : '587'
                                                    : data.port,
                                        }));
                                    }}
                                />
                            </div>
                        </div>
                        <div className="grid gap-4 sm:grid-cols-2">
                            {field('username')}
                            {field('smtp_password')}
                            {field('sender_email')}
                            {field('sender_name')}
                        </div>
                        <div className="flex flex-wrap items-center gap-2">
                            <button type="submit" className={primaryButton} disabled={form.processing || !form.isDirty}>
                                {form.processing ? 'Saving…' : 'Save email settings'}
                            </button>
                            {configured && (
                                <button
                                    type="button"
                                    className={secondaryButton}
                                    disabled={form.isDirty || form.processing || check.processing}
                                    onClick={() => check.post('/admin/mail/check', { preserveScroll: true })}
                                >
                                    {check.processing ? 'Checking…' : 'Check SMTP connection'}
                                </button>
                            )}
                        </div>
                        <p className="text-sm text-muted">
                            The connection check uses saved settings and does not send an email. Changes do not require
                            a worker restart.
                        </p>
                    </form>
                </section>
            </div>
        </AdminLayout>
    );
}
