import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import { AdminLayout } from '../../layouts/AdminLayout';

interface Template {
    kind: string;
    image: string;
    enabled: boolean;
    timeoutSeconds: number;
    revision: number;
}

const field = 'w-full rounded-lg bg-input px-3 py-2 text-sm focus-visible:outline-2 focus-visible:outline-brand';

function TemplateSettings({ template }: { template: Template }) {
    const isApp = template.kind === 'laravel_rust_app';
    const form = useForm({
        image: template.image,
        enabled: template.enabled,
        timeout_seconds: template.timeoutSeconds,
        revision: template.revision,
    });
    function save(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.patch('/admin/pipelines/' + template.kind, { preserveScroll: true, preserveState: false });
    }
    return (
        <section className="rounded-xl bg-surface px-5 py-5 sm:px-6">
            <div className="mb-5 flex flex-wrap items-start justify-between gap-3">
                <div>
                    <h2 className="font-semibold">{isApp ? 'Laravel Rust App' : 'Laravel Rust Crate / Library'}</h2>
                    <p className="mt-1 text-sm text-muted">
                        {isApp ? 'Native app bundle with public assets' : 'Verified Cargo package'}
                    </p>
                </div>
                <span className="rounded-md bg-subtle px-2 py-1 font-mono text-xs text-muted">
                    {template.revision ? 'rev ' + template.revision : 'Not configured'}
                </span>
            </div>
            <form className="space-y-4" onSubmit={save}>
                <label className="block space-y-1">
                    <span className="text-sm font-medium">Worker image</span>
                    <input
                        spellCheck={false}
                        required
                        placeholder="registry.example/ci/rust@sha256:…"
                        className={field + ' font-mono'}
                        value={form.data.image}
                        onChange={(e) => form.setData('image', e.target.value)}
                    />
                    <span className="block text-xs text-muted">
                        Use a preloaded image ID or registry reference pinned to a digest.
                    </span>
                    {form.errors.image && <span className="block text-xs text-danger">{form.errors.image}</span>}
                </label>
                <label className="block max-w-48 space-y-1">
                    <span className="text-sm font-medium">Timeout in seconds</span>
                    <input
                        required
                        type="number"
                        min={60}
                        max={7200}
                        value={form.data.timeout_seconds}
                        className={field}
                        onChange={(e) => form.setData('timeout_seconds', Number(e.target.value))}
                    />
                    {form.errors.timeout_seconds && (
                        <span className="block text-xs text-danger">{form.errors.timeout_seconds}</span>
                    )}
                </label>
                <label className="flex items-center gap-2 text-sm">
                    <input
                        type="checkbox"
                        className="size-4 accent-brand"
                        checked={form.data.enabled}
                        onChange={(e) => form.setData('enabled', e.target.checked)}
                    />
                    Enable branch pipelines and release promotion
                </label>
                <button
                    disabled={form.processing || !form.isDirty}
                    type="submit"
                    className="rounded-lg bg-brand px-3 py-2 text-sm font-medium text-brand-foreground hover:bg-brand-hover disabled:opacity-50"
                >
                    Save template
                </button>
            </form>
        </section>
    );
}

export default function PipelineTemplates({ templates }: { templates: Template[] }) {
    return (
        <AdminLayout
            title="Pipeline templates"
            description="Manage the build policy globally. Repositories inherit the template for their type."
            breadcrumbs={[{ label: 'Admin', href: '/admin' }, { label: 'Pipelines' }]}
        >
            <div className="space-y-4">
                <div className="rounded-xl bg-subtle/60 px-5 py-4 text-sm text-muted">
                    Branch runs lint, test, build, collect reports, and sign artifacts. Releases promote a matching
                    tested build without rebuilding or deploying.
                </div>
                <div className="grid gap-4 xl:grid-cols-2">
                    {templates.map((template) => (
                        <TemplateSettings key={template.kind + ':' + template.revision} template={template} />
                    ))}
                </div>
            </div>
        </AdminLayout>
    );
}
