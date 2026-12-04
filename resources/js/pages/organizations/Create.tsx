import { Link, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AppSelect } from '../../components/AppSelect';
import { AppLayout, type BreadcrumbItem } from '../../layouts/AppLayout';

interface OwnerOption {
    id: number;
    name: string;
    email: string;
    isSelf: boolean;
}

interface AncestorSummary {
    id: number;
    name: string;
    slug: string;
    fullPath: string;
}

interface Props {
    ownerOptions: OwnerOption[];
    parent: AncestorSummary | null;
    ancestors: AncestorSummary[];
}

function toSlug(value: string): string {
    return value
        .toLowerCase()
        .trim()
        .replace(/[^a-z0-9._-]+/g, '-')
        .replace(/^[-_.]+|[-_.]+$/g, '');
}

export default function CreateOrganization({ ownerOptions, parent, ancestors }: Props) {
    const [slugEdited, setSlugEdited] = useState(false);

    const form = useForm({
        name: '',
        slug: '',
        description: '',
        owner_id: '',
    });

    function handleNameChange(value: string) {
        form.setData('name', value);
        if (!slugEdited) {
            form.setData('slug', toSlug(value));
        }
    }

    function handleSlugChange(value: string) {
        setSlugEdited(value.trim().length > 0);
        form.setData('slug', value);
    }

    const postUrl = parent ? `/${parent.fullPath}/-/organizations` : '/organizations';
    const cancelUrl = parent ? `/${parent.fullPath}` : '/dashboard';
    const pathPrefix = parent ? `/${parent.fullPath}/` : '/';

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.transform((data) => ({
            name: data.name,
            slug: data.slug,
            description: data.description,
            owner_id: data.owner_id ? Number(data.owner_id) : null,
        }));
        form.post(postUrl);
    }

    const breadcrumbs: BreadcrumbItem[] = [
        { label: 'Dashboard', href: '/dashboard' },
        ...ancestors.map((ancestor) => ({
            label: ancestor.name,
            href: `/${ancestor.fullPath}`,
        })),
        { label: parent ? 'New Sub-organization' : 'New Organization' },
    ];

    return (
        <AppLayout
            title={parent ? `New Sub-organization in ${parent.name}` : 'New Organization'}
            description={
                parent
                    ? `Create a child organization under /${parent.fullPath}. Members of ${parent.name} automatically inherit access.`
                    : 'Provision a top-level namespace for a team or partner. Admins can view and support every organization without belonging to it.'
            }
            breadcrumbs={breadcrumbs}
        >
            <section className="grid gap-6 md:grid-cols-3">
                <div>
                    <h2 className="text-base font-medium text-ink">
                        {parent ? 'Sub-organization details' : 'Organization details'}
                    </h2>
                    <p className="mt-1 text-sm text-muted">
                        {parent
                            ? `Projects inside this sub-organization will live at /${parent.fullPath}/<slug>/<project> and clone via Git using the same clean path.`
                            : 'Choose a name, clean root URL slug, and optional initial Owner. Projects under this org will clone at git@<host>:<slug>/<project>.git.'}
                    </p>
                </div>

                <div className="rounded-xl bg-surface p-6 md:col-span-2">
                    <form onSubmit={submit} className="space-y-5">
                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="org_name" className="text-sm font-medium text-ink">
                                {parent ? 'Sub-organization name' : 'Organization name'}
                            </label>
                            <input
                                id="org_name"
                                type="text"
                                name="name"
                                required
                                autoFocus
                                placeholder={parent ? 'Beta Client' : 'Acme Engineering'}
                                value={form.data.name}
                                onChange={(event) => handleNameChange(event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {form.errors.name && <p className="text-xs text-danger">{form.errors.name}</p>}
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="org_slug" className="text-sm font-medium text-ink">
                                Namespace path
                            </label>
                            <div className="flex items-center rounded-lg bg-input focus-within:ring-2 focus-within:ring-brand/25">
                                <span className="pl-4 font-mono text-sm text-muted select-none">{pathPrefix}</span>
                                <input
                                    id="org_slug"
                                    type="text"
                                    name="slug"
                                    placeholder={parent ? 'beta-client' : 'acme-engineering'}
                                    value={form.data.slug}
                                    onChange={(event) => handleSlugChange(event.target.value)}
                                    className="w-full rounded-r-lg border border-transparent bg-transparent py-3 pr-4 pl-0.5 font-mono text-base text-ink outline-none placeholder:text-muted/65"
                                />
                            </div>
                            <p className="text-xs text-muted">
                                Lowercase letters, numbers, hyphens, underscores, or interior dots. Leave blank to
                                auto-generate from the name.
                            </p>
                            {form.errors.slug && <p className="text-xs text-danger">{form.errors.slug}</p>}
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="org_owner" className="text-sm font-medium text-ink">
                                Initial owner <span className="font-normal text-muted">(optional)</span>
                            </label>
                            <AppSelect
                                id="org_owner"
                                name="owner_id"
                                value={form.data.owner_id}
                                options={[
                                    {
                                        value: '',
                                        label: parent
                                            ? `Inherit owners from ${parent.name} (assign client owner later)`
                                            : 'No initial owner (assign later)',
                                    },
                                    ...ownerOptions.map((option) => ({
                                        value: String(option.id),
                                        label: `${option.name} (${option.email})${option.isSelf ? ' — You' : ''}`,
                                    })),
                                ]}
                                onValueChange={(owner) => form.setData('owner_id', owner)}
                                aria-invalid={Boolean(form.errors.owner_id)}
                                aria-describedby={
                                    form.errors.owner_id ? 'org_owner_help org_owner_error' : 'org_owner_help'
                                }
                                className="w-full"
                            />
                            <p id="org_owner_help" className="text-xs text-muted">
                                {parent
                                    ? `Owners and admins of ${parent.name} automatically inherit access to this sub-organization.`
                                    : 'As a platform admin, you will always have support access even if you are not listed as a member.'}
                            </p>
                            {form.errors.owner_id && (
                                <p id="org_owner_error" className="text-xs text-danger">
                                    {form.errors.owner_id}
                                </p>
                            )}
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <label htmlFor="org_description" className="text-sm font-medium text-ink">
                                Description <span className="font-normal text-muted">(optional)</span>
                            </label>
                            <textarea
                                id="org_description"
                                name="description"
                                rows={3}
                                placeholder="What does this organization build or manage?"
                                value={form.data.description}
                                onChange={(event) => form.setData('description', event.target.value)}
                                className="w-full rounded-lg border border-transparent bg-input px-4 py-3 text-base text-ink outline-none transition placeholder:text-muted/65 focus:border-brand focus:ring-2 focus:ring-brand/25"
                            />
                            {form.errors.description && (
                                <p className="text-xs text-danger">{form.errors.description}</p>
                            )}
                        </div>

                        <div className="flex items-center gap-3 pt-1">
                            <button
                                type="submit"
                                disabled={form.processing}
                                className="rounded-lg bg-brand px-4 py-2.5 text-sm font-medium text-brand-foreground outline-none transition hover:bg-brand-hover focus-visible:ring-2 focus-visible:ring-brand disabled:opacity-50"
                            >
                                {form.processing
                                    ? 'Creating...'
                                    : parent
                                      ? 'Create sub-organization'
                                      : 'Create organization'}
                            </button>

                            <Link
                                href={cancelUrl}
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
