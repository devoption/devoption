import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { AppSelect, type SelectOption } from '../../components/AppSelect';
import {
    type ClusterScope,
    type Recipients,
    type Target,
    choices,
    FormError,
    input,
    primary,
    scopeNames,
} from '../../components/infrastructure/shared';
import { AdminLayout } from '../../layouts/AdminLayout';

interface Cluster extends Target {
    owner: string;
}

const scopeOptions: SelectOption<ClusterScope>[] = [
    { value: 'shared', label: 'Shared with grants' },
    { value: 'organization', label: 'Dedicated to an organization' },
    { value: 'project', label: 'Dedicated to a project' },
];

export default function Infrastructure({ clusters, recipients }: { clusters: Cluster[]; recipients: Recipients }) {
    const form = useForm({ name: '', scope: 'shared' as ClusterScope, owner: '' });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.transform((data) => ({
            name: data.name,
            scope: data.scope,
            organization_id: data.scope === 'organization' && data.owner ? Number(data.owner) : null,
            project_id: data.scope === 'project' && data.owner ? Number(data.owner) : null,
        }));
        form.post('/admin/infrastructure/clusters');
    }

    const count = clusters.reduce((sum, cluster) => sum + cluster.nodeCount, 0);
    const connected = clusters.reduce((sum, cluster) => sum + cluster.connectedCount, 0);
    const dedicated = form.data.scope !== 'shared';

    return (
        <AdminLayout
            title="Infrastructure"
            description="Organize application nodes into shared and dedicated clusters."
            breadcrumbs={[{ label: 'Admin', href: '/admin' }, { label: 'Infrastructure' }]}
        >
            <div className="space-y-6">
                <dl className="flex flex-wrap gap-7 rounded-xl bg-surface px-5 py-4">
                    {[
                        ['Clusters', clusters.length],
                        ['Nodes', count],
                        ['Connected', connected],
                    ].map(([label, value]) => (
                        <div key={label} className="min-w-24">
                            <dt className="text-xs font-medium text-muted">{label}</dt>
                            <dd className="mt-1 text-2xl font-semibold tabular-nums text-ink">{value}</dd>
                        </div>
                    ))}
                </dl>

                <div className="grid items-start gap-6 xl:grid-cols-[minmax(0,1fr)_320px]">
                    <section aria-labelledby="clusters-heading" className="space-y-3">
                        <h2 id="clusters-heading" className="text-base font-semibold text-ink">
                            Clusters
                        </h2>
                        {clusters.length === 0 ? (
                            <div className="rounded-xl bg-surface p-7">
                                <p className="font-medium text-ink">No clusters yet</p>
                                <p className="mt-1 text-sm text-muted">
                                    Start with a shared cluster and grant a project access when you’re ready.
                                </p>
                            </div>
                        ) : (
                            <ul className="space-y-1 rounded-xl bg-surface p-2">
                                {clusters.map((cluster) => (
                                    <li key={cluster.id}>
                                        <Link
                                            href={'/admin/infrastructure/clusters/' + cluster.id}
                                            className="flex flex-wrap items-center justify-between gap-3 rounded-lg px-3.5 py-3 hover:bg-subtle focus-visible:outline-2 focus-visible:outline-brand"
                                        >
                                            <div className="min-w-0">
                                                <p className="wrap-anywhere text-sm font-semibold text-ink">
                                                    {cluster.name}
                                                </p>
                                                <p className="mt-0.5 text-xs text-muted">
                                                    {scopeNames[cluster.scope]} · {cluster.owner}
                                                </p>
                                            </div>
                                            <span className="rounded-md bg-canvas px-2.5 py-1 text-xs text-muted">
                                                {cluster.connectedCount}/{cluster.nodeCount} connected
                                            </span>
                                        </Link>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </section>

                    <section aria-labelledby="new-cluster" className="space-y-4 rounded-xl bg-surface p-5">
                        <div>
                            <h2 id="new-cluster" className="font-semibold text-ink">
                                Create a cluster
                            </h2>
                            <p className="mt-1 text-sm text-muted">
                                Create a placement boundary. Add nodes after it’s saved.
                            </p>
                        </div>
                        <form onSubmit={submit} className="space-y-4">
                            <div className="space-y-1.5">
                                <label htmlFor="cluster-name" className="block text-sm font-medium text-ink">
                                    Name
                                </label>
                                <input
                                    id="cluster-name"
                                    className={input}
                                    required
                                    maxLength={80}
                                    value={form.data.name}
                                    onChange={(event) => form.setData('name', event.target.value)}
                                    placeholder="Shared applications"
                                />
                                <FormError message={form.errors.name} />
                            </div>
                            <div className="space-y-1.5">
                                <label htmlFor="cluster-scope" className="block text-sm font-medium text-ink">
                                    Access
                                </label>
                                <AppSelect
                                    id="cluster-scope"
                                    value={form.data.scope}
                                    options={scopeOptions}
                                    onValueChange={(scope) => form.setData({ ...form.data, scope, owner: '' })}
                                />
                                <FormError message={form.errors.scope} />
                            </div>
                            {dedicated && (
                                <div className="space-y-1.5">
                                    <label htmlFor="cluster-owner" className="block text-sm font-medium text-ink">
                                        Owner
                                    </label>
                                    <AppSelect
                                        id="cluster-owner"
                                        value={form.data.owner}
                                        options={choices(
                                            form.data.scope === 'organization'
                                                ? recipients.organizations
                                                : recipients.projects,
                                        )}
                                        onValueChange={(value) => form.setData('owner', value)}
                                    />
                                </div>
                            )}
                            <button
                                type="submit"
                                className={primary}
                                disabled={form.processing || !form.data.name.trim() || (dedicated && !form.data.owner)}
                            >
                                Create cluster
                            </button>
                        </form>
                    </section>
                </div>
            </div>
        </AdminLayout>
    );
}
