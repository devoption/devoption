import { useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

export function DeleteBranch({
    url,
    name,
    sha,
    merged,
    label = 'Delete branch',
}: {
    url: string;
    name: string;
    sha: string;
    merged: boolean;
    label?: string;
}) {
    const [confirming, setConfirming] = useState(false);
    const form = useForm({ branch: name, expected_sha: sha, confirm_unmerged: false });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.delete(url, {
            preserveScroll: true,
            onSuccess: () => setConfirming(false),
        });
    }

    if (!confirming) {
        return (
            <button
                type="button"
                onClick={() => {
                    form.setData({ branch: name, expected_sha: sha, confirm_unmerged: false });
                    form.clearErrors();
                    setConfirming(true);
                }}
                className="rounded-lg bg-subtle px-3 py-1.5 text-sm font-medium text-danger hover:bg-danger/10 focus-visible:outline-2 focus-visible:outline-brand"
            >
                {label}
            </button>
        );
    }

    return (
        <form onSubmit={submit} aria-label={`Delete ${name}`} className="space-y-2 rounded-lg bg-canvas/65 p-3 text-sm">
            <p>
                Delete <code className="font-medium wrap-anywhere">{name}</code> at{' '}
                <code className="text-muted">{form.data.expected_sha.slice(0, 12)}</code>? This removes the hosted
                branch.
            </p>
            {!merged && (
                <label className="flex items-start gap-2 text-warning-text">
                    <input
                        type="checkbox"
                        className="mt-1"
                        checked={form.data.confirm_unmerged}
                        onChange={(event) => form.setData('confirm_unmerged', event.currentTarget.checked)}
                    />
                    I understand this branch may contain commits not in the default branch.
                </label>
            )}
            {form.errors.expected_sha && (
                <p role="alert" className="text-danger">
                    {form.errors.expected_sha}
                </p>
            )}
            <div className="flex flex-wrap gap-2">
                <button
                    type="submit"
                    disabled={form.processing || (!merged && !form.data.confirm_unmerged)}
                    className="rounded-lg bg-danger/10 px-3 py-1.5 font-medium text-danger hover:bg-danger/20 disabled:opacity-50"
                >
                    {form.processing ? 'Deleting…' : 'Confirm deletion'}
                </button>
                <button
                    type="button"
                    onClick={() => {
                        form.reset();
                        form.clearErrors();
                        setConfirming(false);
                    }}
                    disabled={form.processing}
                    className="rounded-lg px-3 py-1.5 text-muted hover:bg-subtle"
                >
                    Cancel
                </button>
            </div>
        </form>
    );
}
