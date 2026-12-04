import { Link, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AppSelect } from '../../components/AppSelect';
import { AppLayout, type BreadcrumbItem } from '../../layouts/AppLayout';

interface AncestorLink {
    name: string;
    fullPath: string;
}

interface RepositoryDetail {
    id: number;
    name: string;
    slug: string;
    fullPath: string;
    kindLabel: string;
    defaultBranch: string;
    description: string | null;
    organizationFullPath: string;
    projectName: string;
    projectUrl: string;
    canDelete: boolean;
    ancestors: AncestorLink[];
}

interface BranchInfo {
    name: string;
}

interface Props {
    repository: RepositoryDetail;
    branches: BranchInfo[];
}

export default function RepositorySettings({ repository, branches }: Props) {
    const [confirmingDelete, setConfirmingDelete] = useState(false);

    const detailsForm = useForm({
        name: repository.name,
        slug: repository.slug,
        default_branch: repository.defaultBranch,
        description: repository.description ?? '',
    });

    const deleteForm = useForm({
        confirmation: '',
    });

    const settingsUrl = `/${repository.fullPath}/-/settings`;

    const breadcrumbs: BreadcrumbItem[] = [
        { label: 'Dashboard', href: '/dashboard' },
        ...repository.ancestors.map((ancestor) => ({
            label: ancestor.name,
            href: `/${ancestor.fullPath}`,
        })),
        { label: repository.projectName, href: repository.projectUrl },
        { label: repository.name, href: `/${repository.fullPath}` },
        { label: 'Settings' },
    ];

    function submitDetails(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        detailsForm.patch(settingsUrl, { preserveScroll: true });
    }

    function submitDelete(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        deleteForm.delete(settingsUrl);
    }

    return (
        <AppLayout
            title="Repository Settings"
            description={`Manage path, default branch, and deletion for /${repository.fullPath}.`}
            breadcrumbs={breadcrumbs}
            actions={
                <Link
                    href={`/${repository.fullPath}`}
                    className="rounded-lg bg-subtle px-4 py-2 text-sm font-medium text-ink transition hover:bg-ink/10"
                >
                    Back to repository
                </Link>
            }
        >
            <div className="space-y-12">
                <section className="grid gap-6 md:grid-cols-3">
                    <div>
                        <h2 className="text-base font-medium text-ink">General repository settings</h2>
                        <p className="mt-1 text-sm text-muted">
                            Update the repository display name, namespace slug, default branch, and description.
                        </p>
                    </div>

                    <div className="rounded-xl bg-surface p-6 md:col-span-2">
                        <form onSubmit={submitDetails} className="space-y-5">
                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="name" className="text-sm font-medium text-ink">
                                    Repository name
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
                                    Namespace path
                                </label>
                                <div className="flex items-center rounded-lg bg-input focus-within:ring-2 focus-within:ring-brand/25">
                                    <span className="pl-4 font-mono text-sm text-muted select-none">
                                        /{repository.organizationFullPath}/
                                    </span>
                                    <input
                                        id="slug"
                                        type="text"
                                        required
                                        value={detailsForm.data.slug}
                                        onChange={(event) => detailsForm.setData('slug', event.target.value)}
                                        className="w-full rounded-r-lg border border-transparent bg-transparent py-3 pr-4 pl-0.5 font-mono text-base text-ink outline-none"
                                    />
                                </div>
                                {detailsForm.errors.slug && (
                                    <p className="text-xs text-danger">{detailsForm.errors.slug}</p>
                                )}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="default_branch" className="text-sm font-medium text-ink">
                                    Default branch
                                </label>
                                {branches.length > 0 ? (
                                    <AppSelect
                                        id="default_branch"
                                        value={detailsForm.data.default_branch}
                                        options={branches.map(({ name }) => ({ value: name, label: name }))}
                                        onValueChange={(branch) => detailsForm.setData('default_branch', branch)}
                                        aria-invalid={Boolean(detailsForm.errors.default_branch)}
                                        aria-describedby={
                                            detailsForm.errors.default_branch ? 'default_branch_error' : undefined
                                        }
                                        monospace
                                        className="w-full"
                                    />
                                ) : (
                                    <input
                                        id="default_branch"
                                        type="text"
                                        value={detailsForm.data.default_branch}
                                        onChange={(event) => detailsForm.setData('default_branch', event.target.value)}
                                        aria-invalid={Boolean(detailsForm.errors.default_branch)}
                                        aria-describedby={
                                            detailsForm.errors.default_branch ? 'default_branch_error' : undefined
                                        }
                                        className="w-full rounded-lg border border-transparent bg-input px-4 py-3 font-mono text-base text-ink outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/25"
                                    />
                                )}
                                {detailsForm.errors.default_branch && (
                                    <p id="default_branch_error" className="text-xs text-danger">
                                        {detailsForm.errors.default_branch}
                                    </p>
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

                {repository.canDelete && (
                    <section className="grid gap-6 md:grid-cols-3">
                        <div>
                            <h2 className="text-base font-medium text-danger">Delete repository</h2>
                            <p className="mt-1 text-sm text-muted">
                                Permanently delete <span className="font-mono">{repository.fullPath}</span> and its Git
                                history on disk. This action cannot be undone.
                            </p>
                        </div>

                        <div className="rounded-xl bg-surface p-6 md:col-span-2">
                            {confirmingDelete ? (
                                <form onSubmit={submitDelete} className="space-y-4">
                                    <p className="text-sm text-muted">
                                        Type{' '}
                                        <span className="font-mono font-semibold text-ink">{repository.fullPath}</span>{' '}
                                        to confirm deleting this repository.
                                    </p>

                                    <input
                                        type="text"
                                        required
                                        autoFocus
                                        placeholder={repository.fullPath}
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
                                    Delete repository
                                </button>
                            )}
                        </div>
                    </section>
                )}
            </div>
        </AppLayout>
    );
}
