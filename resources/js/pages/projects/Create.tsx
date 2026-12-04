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

export default function CreateProject({ organization, ancestors, repoKinds }: Props) {
    const [slugEdited, setSlugEdited] = useState(false);
    const [repoSlugEdited, setRepoSlugEdited] = useState(false);

    const form = useForm({
        name: '',
        slug: '',
        description: '',
        create_initial_repo: true,
        repo_name: '',
        repo_slug: '',
        repo_kind: 'laravel_rust_app' as RepositoryKind,
        initialize_template: true,
    });

    function handleNameChange(value: string) {
        const nextSlug = toSlug(value);
        form.setData((prev) => ({
            ...prev,
            name: value,
            slug: slugEdited ? prev.slug : nextSlug,
            repo_name: repoSlugEdited ? prev.repo_name : value,
            repo_slug: repoSlugEdited ? prev.repo_slug : nextSlug,
        }));
    }

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.post(`/${organization.fullPath}/-/projects`);
    }

    const breadcrumbs: BreadcrumbItem[] = [
        { label: 'Dashboard', href: '/dashboard' },
        ...ancestors.map((ancestor) => ({
            label: ancestor.name,
            href: `/${ancestor.fullPath}`,
        })),
        { label: 'New Project' },
    ];

    return (
        <AppLayout
            title={`New Project in ${organization.name}`}
            description="A project groups one or more Git repositories (Laravel Rust apps and Cargo libraries)."
            breadcrumbs={breadcrumbs}
        >
            <form onSubmit={submit} className="space-y-12">
                <section className="grid gap-6 md:grid-cols-3">
                    <div>
                        <h2 className="text-base font-medium text-ink">Project details</h2>
                        <p className="mt-1 text-sm text-muted">
                            Give your project a name and summary. You can add as many Laravel Rust app and library
                            repositories to this project as you need.
                        </p>
                    </div>

                    <div className="space-y-5 rounded-xl bg-surface p-6 md:col-span-2">
                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="project_name" className="text-sm font-medium text-ink">
                                Project name
                            </label>
                            <input
                                id="project_name"
                                type="text"
                                name="name"
                                required
                                autoFocus
                                placeholder="DevOption Platform"
                                value={form.data.name}
                                onChange={(event) => handleNameChange(event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {form.errors.name && <p className="text-xs text-danger">{form.errors.name}</p>}
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="project_slug" className="text-sm font-medium text-ink">
                                Project slug
                            </label>
                            <input
                                id="project_slug"
                                type="text"
                                name="slug"
                                placeholder="devoption-platform"
                                value={form.data.slug}
                                onChange={(event) => {
                                    setSlugEdited(event.target.value.trim().length > 0);
                                    form.setData('slug', event.target.value);
                                }}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 font-mono text-base text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {form.errors.slug && <p className="text-xs text-danger">{form.errors.slug}</p>}
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="project_description" className="text-sm font-medium text-ink">
                                Description <span className="font-normal text-muted">(optional)</span>
                            </label>
                            <textarea
                                id="project_description"
                                name="description"
                                rows={3}
                                placeholder="What does this project deliver?"
                                value={form.data.description}
                                onChange={(event) => form.setData('description', event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {form.errors.description && (
                                <p className="text-xs text-danger">{form.errors.description}</p>
                            )}
                        </div>
                    </div>
                </section>

                <section className="grid gap-6 md:grid-cols-3">
                    <div>
                        <h2 className="text-base font-medium text-ink">Initial Git repository</h2>
                        <p className="mt-1 text-sm text-muted">
                            Create your first Git repository right away under /{organization.fullPath}/&lt;repo&gt;. You
                            can add additional repositories to this project anytime.
                        </p>
                    </div>

                    <div className="space-y-5 rounded-xl bg-surface p-6 md:col-span-2">
                        <label className="flex cursor-pointer items-center gap-3">
                            <input
                                type="checkbox"
                                checked={form.data.create_initial_repo}
                                onChange={(event) => form.setData('create_initial_repo', event.target.checked)}
                                className="size-4 rounded accent-brand"
                            />
                            <span className="text-sm font-medium text-ink">
                                Create an initial Git repository with this project
                            </span>
                        </label>

                        {form.data.create_initial_repo && (
                            <div className="space-y-5 pt-2">
                                <div className="grid gap-3 sm:grid-cols-2">
                                    {repoKinds.map((kind) => {
                                        const selected = form.data.repo_kind === kind.value;
                                        return (
                                            <button
                                                key={kind.value}
                                                type="button"
                                                onClick={() => form.setData('repo_kind', kind.value)}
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

                                <div className="grid gap-4 sm:grid-cols-2">
                                    <div className="flex flex-col gap-1.5">
                                        <label htmlFor="repo_name" className="text-sm font-medium text-ink">
                                            Repository name
                                        </label>
                                        <input
                                            id="repo_name"
                                            type="text"
                                            name="repo_name"
                                            placeholder="devoption.io"
                                            value={form.data.repo_name}
                                            onChange={(event) => {
                                                const val = event.target.value;
                                                form.setData((prev) => ({
                                                    ...prev,
                                                    repo_name: val,
                                                    repo_slug: repoSlugEdited ? prev.repo_slug : toSlug(val),
                                                }));
                                            }}
                                            className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                                        />
                                    </div>

                                    <div className="flex flex-col gap-1.5">
                                        <label htmlFor="repo_slug" className="text-sm font-medium text-ink">
                                            Git repository path
                                        </label>
                                        <div className="flex items-center rounded-lg bg-input focus-within:ring-2 focus-within:ring-brand/25">
                                            <span className="pl-3.5 font-mono text-xs text-muted select-none">
                                                /{organization.fullPath}/
                                            </span>
                                            <input
                                                id="repo_slug"
                                                type="text"
                                                name="repo_slug"
                                                placeholder="devoption.io"
                                                value={form.data.repo_slug}
                                                onChange={(event) => {
                                                    setRepoSlugEdited(event.target.value.trim().length > 0);
                                                    form.setData('repo_slug', event.target.value);
                                                }}
                                                className="w-full rounded-r-lg border border-transparent bg-transparent py-3 pr-3.5 pl-0.5 font-mono text-base text-ink outline-none placeholder:text-muted/65"
                                            />
                                        </div>
                                        {form.errors.repo_slug && (
                                            <p className="text-xs text-danger">{form.errors.repo_slug}</p>
                                        )}
                                    </div>
                                </div>

                                <label className="flex cursor-pointer items-center gap-3">
                                    <input
                                        type="checkbox"
                                        checked={form.data.initialize_template}
                                        onChange={(event) => form.setData('initialize_template', event.target.checked)}
                                        className="size-4 rounded accent-brand"
                                    />
                                    <span className="text-sm text-muted">
                                        Initialize <span className="font-mono text-ink">main</span> branch with a
                                        starter template commit (<span className="font-mono text-ink">Cargo.toml</span>,{' '}
                                        <span className="font-mono text-ink">src/</span>,{' '}
                                        <span className="font-mono text-ink">README.md</span>)
                                    </span>
                                </label>
                            </div>
                        )}

                        <div className="flex items-center gap-3 pt-2">
                            <button
                                type="submit"
                                disabled={form.processing}
                                className="rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground outline-none transition hover:bg-brand-hover focus-visible:ring-2 focus-visible:ring-brand disabled:opacity-50"
                            >
                                {form.processing ? 'Creating...' : 'Create project'}
                            </button>

                            <Link
                                href={`/${organization.fullPath}`}
                                className="rounded-lg bg-subtle px-4 py-2.5 text-sm font-medium text-ink transition hover:bg-ink/10"
                            >
                                Cancel
                            </Link>
                        </div>
                    </div>
                </section>
            </form>
        </AppLayout>
    );
}
