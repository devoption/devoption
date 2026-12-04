import { Link, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AppSelect } from '../../components/AppSelect';
import { RepositoryNav } from '../../components/RepositoryNav';
import { AppLayout } from '../../layouts/AppLayout';
import { type GitTag, type ReleaseRepository, releaseBreadcrumbs } from './releaseTypes';

interface BranchHead {
    name: string;
    commitSha: string;
}

interface TagRow extends GitTag {
    releaseId: number | null;
    movedSinceRelease: boolean;
}

interface Props {
    repository: ReleaseRepository;
    tags: TagRow[];
    branches: BranchHead[];
    moreTags: boolean;
}

export default function RepositoryTags({ repository, tags, branches, moreTags }: Props) {
    const [creating, setCreating] = useState(false);
    const base = `/${repository.fullPath}`;
    const initial = branches.find((branch) => branch.name === repository.defaultBranch) ?? branches[0];
    const form = useForm({ tag_name: '', branch: initial?.name ?? '', commit_sha: initial?.commitSha ?? '' });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.post(`${base}/-/tags`, {
            preserveScroll: true,
            onSuccess: () => {
                form.reset('tag_name');
                setCreating(false);
            },
        });
    }

    return (
        <AppLayout
            title={`Tags · ${repository.name}`}
            description="Mark a commit with a version name. A tag can then become a release."
            breadcrumbs={releaseBreadcrumbs(repository, { label: 'Tags' })}
            actions={
                repository.canManage &&
                branches.length > 0 && (
                    <button
                        type="button"
                        aria-expanded={creating}
                        onClick={() => setCreating(!creating)}
                        className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                    >
                        {creating ? 'Close form' : 'New tag'}
                    </button>
                )
            }
        >
            <div className="space-y-5">
                <RepositoryNav base={base} current="Tags" />
                {creating && (
                    <section className="max-w-2xl rounded-xl bg-surface p-5 sm:p-6" aria-labelledby="create-tag-title">
                        <h2 id="create-tag-title" className="text-base font-semibold">
                            Create a tag
                        </h2>
                        <p className="mt-1 text-sm text-muted">
                            Choose a branch and review its current commit. You can also push a tag from Git to mark an
                            older commit.
                        </p>
                        <form onSubmit={submit} className="mt-5 space-y-4">
                            <div className="grid gap-4 sm:grid-cols-2">
                                <div className="space-y-1.5">
                                    <label htmlFor="tag_name" className="block text-sm font-medium">
                                        Tag name
                                    </label>
                                    <input
                                        id="tag_name"
                                        required
                                        maxLength={160}
                                        placeholder="v1.0.0"
                                        value={form.data.tag_name}
                                        onChange={(event) => form.setData('tag_name', event.target.value)}
                                        aria-invalid={Boolean(form.errors.tag_name)}
                                        aria-describedby={form.errors.tag_name ? 'tag_name_error' : undefined}
                                        className="w-full rounded-lg bg-input px-4 py-3 font-mono text-sm focus-visible:outline-2 focus-visible:outline-brand"
                                    />
                                    {form.errors.tag_name && (
                                        <p id="tag_name_error" className="text-xs text-danger">
                                            {form.errors.tag_name}
                                        </p>
                                    )}
                                </div>
                                <div className="min-w-0 space-y-1.5">
                                    <label htmlFor="tag_branch" className="block text-sm font-medium">
                                        Branch
                                    </label>
                                    <AppSelect
                                        id="tag_branch"
                                        value={form.data.branch}
                                        options={branches.map((branch) => ({ value: branch.name, label: branch.name }))}
                                        onValueChange={(name) => {
                                            const branch = branches.find((candidate) => candidate.name === name);
                                            if (branch)
                                                form.setData((data) => ({
                                                    ...data,
                                                    branch: name,
                                                    commit_sha: branch.commitSha,
                                                }));
                                        }}
                                        aria-invalid={Boolean(form.errors.branch || form.errors.commit_sha)}
                                        aria-describedby={
                                            form.errors.branch || form.errors.commit_sha
                                                ? 'tag_branch_error'
                                                : 'tag_commit'
                                        }
                                        className="w-full"
                                        monospace
                                    />
                                    {(form.errors.branch || form.errors.commit_sha) && (
                                        <p id="tag_branch_error" className="text-xs text-danger">
                                            {form.errors.branch ?? form.errors.commit_sha}
                                        </p>
                                    )}
                                </div>
                            </div>
                            <p id="tag_commit" className="text-xs text-muted">
                                Commit <code className="wrap-anywhere text-ink">{form.data.commit_sha}</code>
                            </p>
                            <button
                                type="submit"
                                disabled={form.processing || !form.data.commit_sha}
                                className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover disabled:opacity-50"
                            >
                                {form.processing ? 'Creating tag…' : 'Create tag'}
                            </button>
                        </form>
                    </section>
                )}

                {tags.length === 0 ? (
                    <section className="rounded-xl bg-surface/65 p-6">
                        <h2 className="text-base font-semibold">No tags yet</h2>
                        <p className="mt-1 text-sm text-muted">
                            {branches.length === 0 && repository.canManage
                                ? 'Push a commit before creating your first tag.'
                                : 'Tags created here or pushed from Git will appear in this list.'}
                        </p>
                    </section>
                ) : (
                    <ul aria-label="Git tags" className="space-y-1 rounded-xl bg-surface/60 p-2">
                        {tags.map((tag) => (
                            <li
                                key={tag.name}
                                className="grid gap-2 rounded-lg px-3 py-3 hover:bg-subtle/55 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-center"
                            >
                                <div className="min-w-0">
                                    <h2 className="font-mono text-sm font-semibold wrap-anywhere">{tag.name}</h2>
                                    <p className="mt-1 text-xs text-muted">
                                        {tag.annotated ? 'Annotated tag' : 'Lightweight tag'} ·{' '}
                                        {tag.commitSha ? (
                                            <code title={tag.commitSha}>{tag.commitSha.slice(0, 12)}</code>
                                        ) : (
                                            'No direct commit target'
                                        )}
                                    </p>
                                    {tag.movedSinceRelease && (
                                        <p className="mt-1 text-xs text-warning-text">
                                            Tag changed after publication. The release still points to its original
                                            commit.
                                        </p>
                                    )}
                                </div>
                                {tag.releaseId !== null ? (
                                    <Link
                                        href={`${base}/-/releases/${tag.releaseId}`}
                                        className="justify-self-start rounded-md px-2 py-1 text-sm font-medium text-brand hover:underline"
                                    >
                                        View release <span className="sr-only">for {tag.name}</span>
                                    </Link>
                                ) : repository.canManage && tag.commitSha ? (
                                    <Link
                                        href={`${base}/-/releases?tag=${encodeURIComponent(tag.name)}`}
                                        className="justify-self-start rounded-md px-2 py-1 text-sm font-medium text-brand hover:underline"
                                    >
                                        Create release <span className="sr-only">for {tag.name}</span>
                                    </Link>
                                ) : null}
                            </li>
                        ))}
                    </ul>
                )}
                {moreTags && (
                    <p className="text-xs text-muted">Showing the 200 most recent tags. Use Git to list all tags.</p>
                )}
            </div>
        </AppLayout>
    );
}
