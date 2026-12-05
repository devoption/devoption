import { Form, Link } from '@inertiajs/react';

import { AdminLayout } from '../../layouts/AdminLayout';

const inputClass =
    'w-full rounded-lg bg-input px-3.5 py-2.5 text-base text-ink outline-none focus:ring-2 focus:ring-brand/50';

const fields = [
    { name: 'first_name', label: 'First name', type: 'text', autoComplete: 'off' },
    { name: 'last_name', label: 'Last name', type: 'text', autoComplete: 'off' },
    { name: 'email', label: 'Email address', type: 'email', autoComplete: 'off' },
] as const;

export default function CreateUser() {
    return (
        <AdminLayout
            title="Create user"
            description="Add an approved member and send them a link to set their password."
            breadcrumbs={[
                { label: 'Admin', href: '/admin' },
                { label: 'Users', href: '/admin/users' },
                { label: 'Create user' },
            ]}
        >
            <Form action="/admin/users" method="post" className="max-w-xl space-y-5 rounded-xl bg-surface p-5 sm:p-6">
                {({ errors, processing }) => (
                    <>
                        <div className="grid gap-4 sm:grid-cols-2">
                            {fields.map(({ name, label, type, autoComplete }) => {
                                const errorId = name + '-error';
                                return (
                                    <div
                                        key={name}
                                        className={name === 'email' ? 'space-y-1.5 sm:col-span-2' : 'space-y-1.5'}
                                    >
                                        <label htmlFor={name} className="block text-sm font-medium text-ink">
                                            {label}
                                        </label>
                                        <input
                                            id={name}
                                            name={name}
                                            type={type}
                                            autoComplete={autoComplete}
                                            required
                                            maxLength={255}
                                            className={inputClass}
                                            aria-invalid={Boolean(errors[name])}
                                            aria-describedby={errors[name] ? errorId : undefined}
                                        />
                                        {errors[name] && (
                                            <p id={errorId} role="alert" className="text-sm text-danger">
                                                {errors[name]}
                                            </p>
                                        )}
                                    </div>
                                );
                            })}
                        </div>
                        <p className="text-sm text-muted">
                            New users start with the Member role. You can change their roles from the Users list.
                        </p>
                        <div className="flex flex-wrap items-center gap-2">
                            <button
                                type="submit"
                                disabled={processing}
                                className="rounded-lg bg-brand px-4 py-2.5 text-sm font-semibold text-brand-foreground transition hover:bg-brand-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand disabled:opacity-50"
                            >
                                {processing ? 'Creating…' : 'Create user'}
                            </button>
                            <Link
                                href="/admin/users"
                                className="rounded-lg px-4 py-2.5 text-sm font-medium text-muted hover:bg-subtle hover:text-ink"
                            >
                                Cancel
                            </Link>
                        </div>
                    </>
                )}
            </Form>
        </AdminLayout>
    );
}
