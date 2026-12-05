import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { AppSelect } from '../../components/AppSelect';
import { RepositoryNav } from '../../components/RepositoryNav';
import { AppLayout } from '../../layouts/AppLayout';
import { newRequestButton } from './mergeRequestTypes';
import { type ReleaseRepository, releaseBreadcrumbs } from './releaseTypes';

export default function NewMergeRequest({
    repository,
    branches,
    preferredSource,
}: {
    repository: ReleaseRepository;
    branches: string[];
    preferredSource: string | null;
}) {
    const base = '/' + repository.fullPath;
    const url = base + '/-/merge-requests';
    const target = branches.includes(repository.defaultBranch)
        ? repository.defaultBranch
        : (branches.find((branch) => branch !== preferredSource) ?? '');
    const sources = branches.filter((branch) => branch !== target);
    const form = useForm({
        source_branch:
            preferredSource && preferredSource !== target ? preferredSource : sources.length === 1 ? sources[0] : '',
        target_branch: target,
        title: '',
        description: '',
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.post(url);
    }

    const options = branches.map((branch) => ({ value: branch, label: branch }));

    return (
        <AppLayout
            title="New merge request"
            description="Choose the branch with your changes and the branch you want to merge into."
            breadcrumbs={releaseBreadcrumbs(repository, { label: 'Merge requests', href: url }, { label: 'New' })}
        >
            <div className="space-y-4">
                <RepositoryNav base={base} current="Merge Requests" />
                {branches.length < 2 ? (
                    <section className="rounded-xl bg-surface p-5">
                        <h2 className="font-semibold">Push a branch first</h2>
                        <p className="mt-1 text-sm text-muted">
                            You need at least two pushed branches to open a merge request.
                        </p>
                    </section>
                ) : (
                    <form onSubmit={submit} className="max-w-3xl space-y-5 rounded-xl bg-surface p-5">
                        <div className="grid gap-4 sm:grid-cols-2">
                            <div className="min-w-0 space-y-1.5">
                                <label htmlFor="target-branch" className="block text-sm font-medium">
                                    Target branch
                                </label>
                                <AppSelect
                                    id="target-branch"
                                    aria-label="Target branch"
                                    value={form.data.target_branch}
                                    options={options}
                                    aria-invalid={Boolean(form.errors.target_branch)}
                                    aria-describedby={form.errors.target_branch ? 'target-error' : undefined}
                                    onValueChange={(branch) =>
                                        form.setData((data) => ({
                                            ...data,
                                            target_branch: branch,
                                            source_branch: data.source_branch === branch ? '' : data.source_branch,
                                        }))
                                    }
                                    monospace
                                    className="w-full"
                                />
                                <FieldError id="target-error" value={form.errors.target_branch} />
                            </div>
                            <div className="min-w-0 space-y-1.5">
                                <label htmlFor="source-branch" className="block text-sm font-medium">
                                    Source branch
                                </label>
                                <AppSelect
                                    id="source-branch"
                                    aria-label="Source branch"
                                    value={form.data.source_branch}
                                    options={options.filter(({ value }) => value !== form.data.target_branch)}
                                    aria-invalid={Boolean(form.errors.source_branch)}
                                    aria-describedby={form.errors.source_branch ? 'source-error' : undefined}
                                    onValueChange={(branch) => form.setData('source_branch', branch)}
                                    placeholder="Select a branch"
                                    monospace
                                    className="w-full"
                                />
                                <FieldError id="source-error" value={form.errors.source_branch} />
                            </div>
                        </div>
                        <div className="space-y-1.5">
                            <label htmlFor="request-title" className="block text-sm font-medium">
                                Title
                            </label>
                            <input
                                id="request-title"
                                value={form.data.title}
                                onChange={(event) => form.setData('title', event.target.value)}
                                required
                                maxLength={160}
                                aria-invalid={Boolean(form.errors.title)}
                                aria-describedby={form.errors.title ? 'title-error' : undefined}
                                className="w-full rounded-lg bg-input px-3 py-2 text-sm focus-visible:outline-2 focus-visible:outline-brand"
                                placeholder="Summarize the change"
                            />
                            <FieldError id="title-error" value={form.errors.title} />
                        </div>
                        <div className="space-y-1.5">
                            <label htmlFor="request-description" className="block text-sm font-medium">
                                Description <span className="font-normal text-muted">(optional)</span>
                            </label>
                            <textarea
                                id="request-description"
                                value={form.data.description}
                                rows={5}
                                onChange={(event) => form.setData('description', event.target.value)}
                                maxLength={8000}
                                aria-invalid={Boolean(form.errors.description)}
                                aria-describedby={form.errors.description ? 'description-error' : undefined}
                                className="w-full rounded-lg bg-input px-3 py-2 text-sm focus-visible:outline-2 focus-visible:outline-brand"
                                placeholder="Explain why this change is needed"
                            />
                            <FieldError id="description-error" value={form.errors.description} />
                        </div>
                        <div className="flex items-center gap-4">
                            <button
                                type="submit"
                                className={newRequestButton}
                                disabled={form.processing || !form.data.source_branch || !form.data.target_branch}
                            >
                                {form.processing ? 'Opening…' : 'Open merge request'}
                            </button>
                            <Link href={url} className="text-sm text-muted hover:text-ink">
                                Cancel
                            </Link>
                        </div>
                    </form>
                )}
            </div>
        </AppLayout>
    );
}

function FieldError({ id, value }: { id: string; value?: string }) {
    return value ? (
        <p id={id} role="alert" className="text-sm text-danger">
            {value}
        </p>
    ) : null;
}
