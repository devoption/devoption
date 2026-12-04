import { Link, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AppLayout, type BreadcrumbItem } from '../../layouts/AppLayout';

type RepositoryKind = 'laravel_rust_app' | 'laravel_rust_library';

interface AncestorLink {
    name: string;
    fullPath: string;
}

interface RepoKindOption {
    value: RepositoryKind;
    label: string;
    shortLabel: string;
    description: string;
}

interface Props {
    organization: {
        id: number;
        name: string;
        fullPath: string;
    };
    project: {
        id: number;
        name: string;
        slug: string;
        url: string;
    };
    ancestors: AncestorLink[];
    repoKinds: RepoKindOption[];
}

function toSlug(value: string): string {
    return value
        .toLowerCase()
        .trim()
        .replace(/[^a-z0-9._-]+/g, '-')
        .replace(/^[-_.]+|[-_.]+$/g, '');
}

export default function CreateRepository({ organization, project, ancestors, repoKinds }: Props) {
    const [slugEdited, setSlugEdited] = useState(false);

    const form = useForm({
        name: '',
        slug: '',
        kind: 'laravel_rust_app' as RepositoryKind,
        default_branch: 'main',
        description: '',
        initialize_template: true,
    });

    function handleNameChange(value: string) {
        form.setData((prev) => ({
            ...prev,
            name: value,
            slug: slugEdited ? prev.slug : toSlug(value),
        }));
    }

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.post(`/${organization.fullPath}/-/projects/${project.slug}/repositories`);
    }

    const breadcrumbs: BreadcrumbItem[] = [
        { label: 'Dashboard', href: '/dashboard' },
        ...ancestors.map((ancestor) => ({
            label: ancestor.name,
            href: `/${ancestor.fullPath}`,
        })),
        { label: project.name, href: project.url },
        { label: 'Add Repository' },
    ];

    return (
        <AppLayout
            title={`Add Repository to ${project.name}`}
            description="Create a new Git repository for a Laravel Rust application or Cargo library crate."
            breadcrumbs={breadcrumbs}
        >
            <section className="grid gap-6 md:grid-cols-3">
                <div>
                    <h2 className="text-base font-medium text-ink">Repository configuration</h2>
                    <p className="mt-1 text-sm text-muted">
                        Choose a repository type and clean namespace slug. Your repository will be accessible at{' '}
                        <span className="font-mono text-ink">/{organization.fullPath}/&lt;slug&gt;</span> and cloneable
                        over Git.
                    </p>
                </div>

                <div className="rounded-xl bg-surface p-6 md:col-span-2">
                    <form onSubmit={submit} className="space-y-6">
                        <div className="space-y-2">
                            <p className="text-sm font-medium text-ink">Repository type</p>
                            <div className="grid gap-3 sm:grid-cols-2">
                                {repoKinds.map((kind) => {
                                    const selected = form.data.kind === kind.value;
                                    return (
                                        <button
                                            key={kind.value}
                                            type="button"
                                            onClick={() => form.setData('kind', kind.value)}
                                            className={`rounded-xl p-4 text-left transition ${
                                                selected
                                                    ? 'bg-brand-subtle text-ink ring-2 ring-brand'
                                                    : 'bg-canvas/65 text-ink hover:bg-canvas'
                                            }`}
                                        >
                                            <div className="flex items-center justify-between gap-2">
                                                <span className="text-sm font-semibold">{kind.label}</span>
                                                <span className="rounded-md bg-subtle px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-muted">
                                                    {kind.shortLabel}
                                                </span>
                                            </div>
                                            <p className="mt-1.5 text-xs leading-relaxed text-muted">
                                                {kind.description}
                                            </p>
                                        </button>
                                    );
                                })}
                            </div>
                        </div>

                        <div className="grid gap-4 sm:grid-cols-2">
                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="repo_name" className="text-sm font-medium text-ink">
                                    Repository name
                                </label>
                                <input
                                    id="repo_name"
                                    type="text"
                                    required
                                    autoFocus
                                    placeholder={
                                        form.data.kind === 'laravel_rust_app' ? 'devoption.io' : 'laravel-billing'
                                    }
                                    value={form.data.name}
                                    onChange={(event) => handleNameChange(event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {form.errors.name && <p className="text-xs text-danger">{form.errors.name}</p>}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="default_branch" className="text-sm font-medium text-ink">
                                    Default branch
                                </label>
                                <input
                                    id="default_branch"
                                    type="text"
                                    value={form.data.default_branch}
                                    onChange={(event) => form.setData('default_branch', event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 font-mono text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {form.errors.default_branch && (
                                    <p className="text-xs text-danger">{form.errors.default_branch}</p>
                                )}
                            </div>
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="repo_slug" className="text-sm font-medium text-ink">
                                Namespace path
                            </label>
                            <div className="flex items-center rounded-lg bg-input focus-within:ring-2 focus-within:ring-brand/25">
                                <span className="pl-4 font-mono text-sm text-muted select-none">
                                    /{organization.fullPath}/
                                </span>
                                <input
                                    id="repo_slug"
                                    type="text"
                                    placeholder={
                                        form.data.kind === 'laravel_rust_app' ? 'devoption.io' : 'laravel-billing'
                                    }
                                    value={form.data.slug}
                                    onChange={(event) => {
                                        setSlugEdited(event.target.value.trim().length > 0);
                                        form.setData('slug', event.target.value);
                                    }}
                                    className="w-full rounded-r-lg border border-transparent bg-transparent py-3 pr-4 pl-0.5 font-mono text-base text-ink outline-none placeholder:text-muted/65"
                                />
                            </div>
                            <p className="text-xs text-muted">
                                Git SSH path:{' '}
                                <span className="font-mono text-ink">
                                    git@lab.test:{organization.fullPath}/{form.data.slug || '<slug>'}.git
                                </span>
                            </p>
                            {form.errors.slug && <p className="text-xs text-danger">{form.errors.slug}</p>}
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="repo_description" className="text-sm font-medium text-ink">
                                Description <span className="font-normal text-muted">(optional)</span>
                            </label>
                            <textarea
                                id="repo_description"
                                rows={3}
                                placeholder="Briefly describe what this repository contains."
                                value={form.data.description}
                                onChange={(event) => form.setData('description', event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {form.errors.description && (
                                <p className="text-xs text-danger">{form.errors.description}</p>
                            )}
                        </div>

                        <label className="flex cursor-pointer items-center gap-3">
                            <input
                                type="checkbox"
                                checked={form.data.initialize_template}
                                onChange={(event) => form.setData('initialize_template', event.target.checked)}
                                className="size-4 rounded accent-brand"
                            />
                            <span className="text-sm text-muted">
                                Initialize with a starter{' '}
                                <span className="font-medium text-ink">
                                    {form.data.kind === 'laravel_rust_app'
                                        ? 'Laravel Rust App'
                                        : 'Laravel Rust Library'}
                                </span>{' '}
                                commit on{' '}
                                <span className="font-mono text-ink">{form.data.default_branch || 'main'}</span>
                            </span>
                        </label>

                        <div className="flex items-center gap-3 pt-1">
                            <button
                                type="submit"
                                disabled={form.processing}
                                className="rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover disabled:opacity-50"
                            >
                                {form.processing ? 'Creating...' : 'Create repository'}
                            </button>

                            <Link
                                href={project.url}
                                className="rounded-lg bg-subtle px-4 py-2.5 text-sm font-medium text-ink transition hover:bg-ink/10"
                            >
                                Cancel
                            </Link>
                        </div>
                    </form>
                </div>
            </section>
        </AppLayout>
    );
}
