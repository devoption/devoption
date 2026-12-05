import { useForm } from '@inertiajs/react';

export function ImpersonationBanner({ name }: { name: string }) {
    const form = useForm({});

    return (
        <section
            aria-label="Impersonation"
            className="flex flex-wrap items-center justify-between gap-2 bg-warning-bg px-6 py-2 text-sm text-warning-text lg:px-8"
        >
            <p className="min-w-0 wrap-anywhere">
                <strong>Viewing as {name}.</strong> Read-only support session
            </p>
            <button
                type="button"
                onClick={() => form.post('/impersonation/stop')}
                disabled={form.processing}
                className="shrink-0 rounded-md bg-canvas/70 px-3 py-1.5 text-xs font-semibold text-ink hover:bg-canvas focus-visible:outline-2 focus-visible:outline-current disabled:opacity-50"
            >
                {form.processing ? 'Returning…' : 'Back to Admin Users'}
            </button>
        </section>
    );
}
