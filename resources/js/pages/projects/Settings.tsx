import { Link, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AppLayout, type BreadcrumbItem } from '../../layouts/AppLayout';

interface AncestorLink {
    name: string;
    fullPath: string;
}

interface ProjectDetail {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    organizationName: string;
    organizationFullPath: string;
    repositoriesCount: number;
    isSupportView: boolean;
    canManage: boolean;
    canDelete: boolean;
    ancestors: AncestorLink[];
}

interface Props {
    project: ProjectDetail;
}

export default function ProjectSettings({ project }: Props) {
    const [confirmingDelete, setConfirmingDelete] = useState(false);

    const detailsForm = useForm({
        name: project.name,
        slug: project.slug,
        description: project.description ?? '',
    });

    const deleteForm = useForm({
        confirmation: '',
    });

    const projectBase = `/${project.organizationFullPath}/-/projects/${project.slug}`;

    const breadcrumbs: BreadcrumbItem[] = [
        { label: 'Dashboard', href: '/dashboard' },
        ...project.ancestors.map((ancestor) => ({
            label: ancestor.name,
            href: `/${ancestor.fullPath}`,
        })),
        { label: project.name, href: projectBase },
        { label: 'Settings' },
    ];

    function submitDetails(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        detailsForm.patch(`${projectBase}/settings`, { preserveScroll: true });
    }

    function submitDelete(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        deleteForm.delete(`${projectBase}/settings`);
    }

    return (
        <AppLayout
            title="Project Settings"
            description={`Manage metadata and lifecycle for ${project.name}.`}
            breadcrumbs={breadcrumbs}
            actions={
                <Link
                    href={projectBase}
                    className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                >
                    Back to project
                </Link>
            }
        >
            <div className="space-y-12">
                <section className="grid gap-6 md:grid-cols-3">
                    <div>
                        <h2 className="text-base font-medium text-ink">General information</h2>
                        <p className="mt-1 text-sm text-muted">
                            Update the project name, slug, and description. Renaming a project does not change its
                            repositories' Git clone URLs.
                        </p>
                    </div>

                    <div className="rounded-xl bg-surface p-6 md:col-span-2">
                        <form onSubmit={submitDetails} className="space-y-5">
                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="name" className="text-sm font-medium text-ink">
                                    Project name
                                </label>
                                <input
                                    id="name"
                                    type="text"
                                    required
                                    value={detailsForm.data.name}
                                    onChange={(event) => detailsForm.setData('name', event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {detailsForm.errors.name && (
                                    <p className="text-xs text-danger">{detailsForm.errors.name}</p>
                                )}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="slug" className="text-sm font-medium text-ink">
                                    Project slug
                                </label>
                                <input
                                    id="slug"
                                    type="text"
                                    required
                                    value={detailsForm.data.slug}
                                    onChange={(event) => detailsForm.setData('slug', event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 font-mono text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {detailsForm.errors.slug && (
                                    <p className="text-xs text-danger">{detailsForm.errors.slug}</p>
                                )}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="description" className="text-sm font-medium text-ink">
                                    Description
                                </label>
                                <textarea
                                    id="description"
                                    rows={3}
                                    value={detailsForm.data.description}
                                    onChange={(event) => detailsForm.setData('description', event.target.value)}
                                    className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                />
                                {detailsForm.errors.description && (
                                    <p className="text-xs text-danger">{detailsForm.errors.description}</p>
                                )}
                            </div>

                            <div>
                                <button
                                    type="submit"
                                    disabled={detailsForm.processing}
                                    className="rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover disabled:opacity-50"
                                >
                                    {detailsForm.processing ? 'Saving...' : 'Save changes'}
                                </button>
                            </div>
                        </form>
                    </div>
                </section>

                {project.canDelete && (
                    <section className="grid gap-6 md:grid-cols-3">
                        <div>
                            <h2 className="text-base font-medium text-danger">Delete project</h2>
                            <p className="mt-1 text-sm text-muted">
                                Permanently delete {project.name}
                                {project.repositoriesCount > 0
                                    ? ` and its ${project.repositoriesCount} Git ${project.repositoriesCount === 1 ? 'repository' : 'repositories'}`
                                    : ''}
                                . This cannot be undone.
                            </p>
                        </div>

                        <div className="rounded-xl bg-surface p-6 md:col-span-2">
                            {confirmingDelete ? (
                                <form onSubmit={submitDelete} className="space-y-4">
                                    <p className="text-sm text-muted">
                                        Type <span className="font-mono font-semibold text-ink">{project.slug}</span> to
                                        confirm deleting this project.
                                    </p>

                                    <input
                                        type="text"
                                        required
                                        autoFocus
                                        placeholder={project.slug}
                                        value={deleteForm.data.confirmation}
                                        onChange={(event) => deleteForm.setData('confirmation', event.target.value)}
                                        className="w-full rounded-lg border border-transparent bg-input px-4 py-3 font-mono text-base text-ink outline-none transition focus:border-danger focus:ring-2 focus:ring-danger/25"
                                    />
                                    {deleteForm.errors.confirmation && (
                                        <p className="text-xs text-danger">{deleteForm.errors.confirmation}</p>
                                    )}

                                    <div className="flex items-center gap-2.5">
                                        <button
                                            type="submit"
                                            disabled={deleteForm.processing}
                                            className="rounded-lg bg-danger px-4 py-2.5 text-sm font-medium text-white transition hover:opacity-90 disabled:opacity-50"
                                        >
                                            {deleteForm.processing ? 'Deleting...' : 'Permanently delete'}
                                        </button>
                                        <button
                                            type="button"
                                            onClick={() => {
                                                setConfirmingDelete(false);
                                                deleteForm.reset();
                                                deleteForm.clearErrors();
                                            }}
                                            className="rounded-lg bg-subtle px-4 py-2.5 text-sm font-medium text-ink transition hover:bg-ink/10"
                                        >
                                            Cancel
                                        </button>
                                    </div>
                                </form>
                            ) : (
                                <button
                                    type="button"
                                    onClick={() => setConfirmingDelete(true)}
                                    className="rounded-lg bg-danger/12 px-4 py-2.5 text-sm font-medium text-danger transition hover:bg-danger/20"
                                >
                                    Delete project
                                </button>
                            )}
                        </div>
                    </section>
                )}
            </div>
        </AppLayout>
    );
}
