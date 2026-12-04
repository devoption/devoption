import { Link, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AppSelect } from '../../components/AppSelect';
import { RepositoryNav } from '../../components/RepositoryNav';
import { formatAdminDate } from '../../components/admin/types';
import { AppLayout } from '../../layouts/AppLayout';
import { type GitTag, type ReleaseRepository, type ReleaseSummary, releaseBreadcrumbs } from './releaseTypes';

interface Props {
    repository: ReleaseRepository;
    releases: ReleaseSummary[];
    availableTags: GitTag[];
    selectedTag: string | null;
    older: number | null;
    isOlderPage: boolean;
}

const fieldClass =
    'w-full rounded-lg bg-input px-4 py-3 text-sm text-ink focus-visible:outline-2 focus-visible:outline-brand';

export default function RepositoryReleases({
    repository,
    releases,
    availableTags,
    selectedTag,
    older,
    isOlderPage,
}: Props) {
    const base = `/${repository.fullPath}`;
    const [drafting, setDrafting] = useState(Boolean(selectedTag));
    const initialTag = availableTags.find((tag) => tag.name === selectedTag);
    const form = useForm({
        tag_name: initialTag?.name ?? '',
        tag_object_sha: initialTag?.objectSha ?? '',
        commit_sha: initialTag?.commitSha ?? '',
        title: '',
        notes: '',
        docs_path: '',
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.post(`${base}/-/releases`);
    }

    return (
        <AppLayout
            title={`Releases · ${repository.name}`}
            description="Publish a Git tag as a fixed version of this repository."
            breadcrumbs={releaseBreadcrumbs(repository, { label: 'Releases' })}
            actions={
                repository.canManage &&
                (availableTags.length > 0 ? (
                    <button
                        type="button"
                        aria-expanded={drafting}
                        onClick={() => setDrafting(!drafting)}
                        className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                    >
                        {drafting ? 'Close form' : 'New release'}
                    </button>
                ) : (
                    <Link
                        href={`${base}/-/tags`}
                        className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink hover:bg-ink/10"
                    >
                        Manage tags
                    </Link>
                ))
            }
        >
            <div className="space-y-5">
                <RepositoryNav base={base} current="Releases" />
                {drafting && repository.canManage && (
                    <section
                        aria-labelledby="publish-release-title"
                        className="max-w-2xl rounded-xl bg-surface p-5 sm:p-6"
                    >
                        <h2 id="publish-release-title" className="text-base font-semibold">
                            New release
                        </h2>
                        <p className="mt-1 text-sm text-muted">
                            Publishing records this tag and commit. The release stays pinned even if the Git tag moves.
                        </p>
                        <form onSubmit={submit} className="mt-5 space-y-4">
                            <div className="space-y-1.5">
                                <label htmlFor="release_tag" className="block text-sm font-medium">
                                    Git tag
                                </label>
                                <AppSelect
                                    id="release_tag"
                                    value={form.data.tag_name}
                                    placeholder="Choose a tag"
                                    options={availableTags.map((tag) => ({
                                        value: tag.name,
                                        label: `${tag.name} · ${tag.commitSha?.slice(0, 12) ?? ''}`,
                                    }))}
                                    onValueChange={(name) => {
                                        const tag = availableTags.find((candidate) => candidate.name === name);
                                        if (tag?.commitSha)
                                            form.setData((data) => ({
                                                ...data,
                                                tag_name: name,
                                                tag_object_sha: tag.objectSha,
                                                commit_sha: tag.commitSha ?? '',
                                            }));
                                    }}
                                    aria-invalid={Boolean(
                                        form.errors.tag_name || form.errors.tag_object_sha || form.errors.commit_sha,
                                    )}
                                    aria-describedby="release_tag_help"
                                    className="w-full"
                                    monospace
                                />
                                <p
                                    id="release_tag_help"
                                    className={`text-xs ${form.errors.tag_name ? 'text-danger' : 'text-muted'}`}
                                >
                                    {form.errors.tag_name ??
                                        form.errors.tag_object_sha ??
                                        form.errors.commit_sha ??
                                        (form.data.commit_sha ? (
                                            <code className="wrap-anywhere">{form.data.commit_sha}</code>
                                        ) : (
                                            'Only unpublished tags that point to a commit are available.'
                                        ))}
                                </p>
                            </div>
                            <div className="space-y-1.5">
                                <label htmlFor="release_title" className="block text-sm font-medium">
                                    Title <span className="font-normal text-muted">(optional)</span>
                                </label>
                                <input
                                    id="release_title"
                                    maxLength={160}
                                    placeholder={form.data.tag_name || 'Defaults to the tag name'}
                                    value={form.data.title}
                                    onChange={(event) => form.setData('title', event.target.value)}
                                    className={fieldClass}
                                />
                                {form.errors.title && <p className="text-xs text-danger">{form.errors.title}</p>}
                            </div>
                            <div className="space-y-1.5">
                                <label htmlFor="release_notes" className="block text-sm font-medium">
                                    Release notes <span className="font-normal text-muted">(optional)</span>
                                </label>
                                <textarea
                                    id="release_notes"
                                    rows={4}
                                    maxLength={8000}
                                    placeholder="What changed in this version? Markdown supported."
                                    value={form.data.notes}
                                    onChange={(event) => form.setData('notes', event.target.value)}
                                    className={fieldClass}
                                />
                                {form.errors.notes && <p className="text-xs text-danger">{form.errors.notes}</p>}
                            </div>
                            <div className="space-y-1.5">
                                <label htmlFor="release_docs" className="block text-sm font-medium">
                                    Documentation path <span className="font-normal text-muted">(optional)</span>
                                </label>
                                <input
                                    id="release_docs"
                                    maxLength={240}
                                    placeholder="docs or README.md"
                                    value={form.data.docs_path}
                                    onChange={(event) => form.setData('docs_path', event.target.value)}
                                    aria-invalid={Boolean(form.errors.docs_path)}
                                    aria-describedby="release_docs_help"
                                    className={`${fieldClass} font-mono`}
                                />
                                <p
                                    id="release_docs_help"
                                    className={`text-xs ${form.errors.docs_path ? 'text-danger' : 'text-muted'}`}
                                >
                                    {form.errors.docs_path ??
                                        'Attach a snapshot of Markdown and text files from this path at the release commit.'}
                                </p>
                            </div>
                            <button
                                type="submit"
                                disabled={form.processing || !form.data.commit_sha}
                                className="rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover disabled:opacity-50"
                            >
                                {form.processing ? 'Publishing release…' : 'Publish release'}
                            </button>
                        </form>
                    </section>
                )}

                {releases.length === 0 ? (
                    <section className="rounded-xl bg-surface/65 p-6">
                        <h2 className="text-base font-semibold">
                            {isOlderPage ? 'No more releases' : 'No releases yet'}
                        </h2>
                        <p className="mt-1 text-sm text-muted">
                            {isOlderPage
                                ? 'Return to the latest releases to continue browsing.'
                                : 'Published versions will appear here. Each version records its tag and exact commit.'}
                        </p>
                    </section>
                ) : (
                    <ul aria-label="Published releases" className="space-y-1 rounded-xl bg-surface/60 p-2">
                        {releases.map((release) => (
                            <li key={release.id}>
                                <Link
                                    href={`${base}/-/releases/${release.id}`}
                                    className="group flex flex-wrap items-center justify-between gap-x-4 gap-y-1 rounded-lg px-3 py-3 hover:bg-subtle/55 focus-visible:outline-2 focus-visible:outline-brand"
                                >
                                    <span className="min-w-0">
                                        <span className="block text-sm font-semibold wrap-anywhere group-hover:text-brand">
                                            {release.title}{' '}
                                            <span aria-hidden="true" className="ml-1 text-muted">
                                                →
                                            </span>
                                        </span>
                                        <span className="mt-1 block font-mono text-xs wrap-anywhere text-muted">
                                            {release.tagName} · {release.commitSha.slice(0, 12)}
                                        </span>
                                    </span>
                                    <time dateTime={release.createdAt} className="text-xs text-muted">
                                        {formatAdminDate(release.createdAt)}
                                    </time>
                                </Link>
                            </li>
                        ))}
                    </ul>
                )}
                {(older !== null || isOlderPage) && (
                    <nav aria-label="Release pages" className="flex gap-4 text-sm text-brand">
                        {isOlderPage && (
                            <Link href={`${base}/-/releases`} className="hover:underline">
                                Latest releases
                            </Link>
                        )}
                        {older !== null && (
                            <Link href={`${base}/-/releases?before=${older}`} className="hover:underline">
                                Older releases →
                            </Link>
                        )}
                    </nav>
                )}
            </div>
        </AppLayout>
    );
}
