import { router, useForm, usePage } from '@inertiajs/react';
import { type FormEvent, useEffect, useState } from 'react';

import { AppSelect } from '../../components/AppSelect';
import { formatAdminDate, formatObservationTime } from '../../components/admin/types';
import {
    type Architecture,
    type ClusterScope,
    type NodeStatus,
    type Recipients,
    choices,
    FormError,
    input,
    primary,
    scopeNames,
    secondary,
    statuses,
} from '../../components/infrastructure/shared';
import { AdminLayout } from '../../layouts/AdminLayout';

type NodeResources = {
    cpuCount: number;
    load: number;
    memoryUsed: number;
    memoryTotal: number;
    diskUsed: number;
    diskTotal: number;
    sampledAt: string;
    fresh: boolean;
};

function CapacityStat({ label, used, total }: { label: string; used: number; total: number }) {
    const percent = Math.round((100 * used) / total);
    const gib = (bytes: number) => (bytes / 1024 ** 3).toFixed(1);
    return (
        <div className="min-w-0">
            <dt className="text-xs text-muted">{label}</dt>
            <dd className="font-mono text-xs text-ink">
                {gib(used)} / {gib(total)} GiB
            </dd>
            <dd>
                <div
                    className="mt-1 h-1 overflow-hidden rounded-full bg-surface"
                    role="meter"
                    aria-label={label}
                    aria-valuenow={percent}
                    aria-valuemin={0}
                    aria-valuemax={100}
                >
                    <div className="h-full rounded-full bg-brand" style={{ width: percent + '%' }} />
                </div>
            </dd>
        </div>
    );
}

function ResourceUsage({ metrics }: { metrics: NodeResources | null }) {
    return (
        <div className="w-full rounded-md bg-subtle/55 px-3 py-2.5">
            {metrics ? (
                <>
                    <dl className="grid gap-3 sm:grid-cols-3">
                        <div>
                            <dt className="text-xs text-muted">1 min load</dt>
                            <dd className="font-mono text-xs text-ink">
                                {metrics.load.toFixed(2)} · {metrics.cpuCount} vCPU
                            </dd>
                        </div>
                        <CapacityStat label="Memory" used={metrics.memoryUsed} total={metrics.memoryTotal} />
                        <CapacityStat label="App disk" used={metrics.diskUsed} total={metrics.diskTotal} />
                    </dl>
                    <p className="mt-2 text-xs text-muted">
                        {metrics.fresh ? 'Sampled ' : 'Stale sample from '}
                        <time dateTime={metrics.sampledAt}>{formatObservationTime(metrics.sampledAt)}</time>
                    </p>
                </>
            ) : (
                <p className="text-xs text-muted">No resource observations yet.</p>
            )}
        </div>
    );
}

type Cluster = { id: number; name: string; scope: ClusterScope; owner: string };
type Node = {
    id: number;
    name: string;
    architecture: Architecture;
    status: NodeStatus;
    lastSeenAt: string | null;
    credentialExpiresAt: string | null;
    resources: NodeResources | null;
};
type Grant = { id: number; name: string; scope: string };
type Event = { id: number; event: string; actorId: number | null; detail: string | null; occurredAt: string };
type Invitation = { token: string; nodeId: number; expiresAt: string; url: string };

const architectureOptions = [
    { value: 'x86_64', label: 'Linux x86-64' },
    { value: 'aarch64', label: 'Linux ARM64' },
] as const;

const eventLabels: Record<string, string> = {
    cluster_created: 'Cluster created',
    access_granted: 'Placement access granted',
    access_revoked: 'Placement access removed',
    node_registered: 'Node added',
    invitation_issued: 'Enrollment invitation issued',
    node_enrolled: 'Node checked in for the first time with a new credential',
    node_revoked: 'Node access revoked',
};

function Enrollment({ invitation, node }: { invitation: Invitation; node?: Node }) {
    const [copy, setCopy] = useState('');
    return (
        <section aria-labelledby="invitation-heading" className="space-y-3 rounded-xl bg-brand-subtle p-5">
            <div>
                <h2 id="invitation-heading" className="font-semibold text-ink">
                    Enroll {node?.name ?? 'node #' + invitation.nodeId}
                </h2>
                <p className="mt-1 text-sm text-muted">
                    This invitation is shown once and expires {formatAdminDate(invitation.expiresAt)}. Enter it in the
                    node helper when prompted.
                </p>
            </div>
            <code className="block overflow-auto rounded-md bg-canvas px-3 py-2 text-xs text-ink">
                python3 check-in.py enroll --url {invitation.url} --credential-file ./devoption-node.json
            </code>
            <div className="flex flex-wrap items-center gap-2">
                <code className="wrap-anywhere rounded-md bg-canvas px-3 py-2 text-xs text-ink">
                    {invitation.token}
                </code>
                <button
                    type="button"
                    className={secondary}
                    onClick={async () => {
                        try {
                            await navigator.clipboard.writeText(invitation.token);
                            setCopy('Copied');
                        } catch {
                            setCopy('Select the invitation to copy it.');
                        }
                    }}
                >
                    Copy invitation
                </button>
                <span className="text-xs text-muted" aria-live="polite">
                    {copy}
                </span>
            </div>
        </section>
    );
}

export default function ClusterDetails({
    cluster,
    nodes,
    grants,
    recipients,
    events,
    canIssueInvitation,
}: {
    cluster: Cluster;
    nodes: Node[];
    grants: Grant[];
    recipients: Recipients | null;
    events: Event[];
    canIssueInvitation: boolean;
}) {
    const base = '/admin/infrastructure/clusters/' + cluster.id;
    const invitation = usePage().flash.nodeInvitation as Invitation | undefined;
    const nodeForm = useForm({ name: '', architecture: 'x86_64' as Architecture });
    const grantForm = useForm({ scope: 'organization' as 'organization' | 'project', recipient: '' });
    const action = useForm({});
    useEffect(() => {
        if (invitation) return;
        const timer = window.setInterval(() => {
            if (document.visibilityState === 'visible') router.reload({ only: ['nodes'] });
        }, 15000);
        return () => window.clearInterval(timer);
    }, [invitation]);

    function addNode(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        nodeForm.post(base + '/nodes', { preserveScroll: true, onSuccess: () => nodeForm.reset('name') });
    }

    function addGrant(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        grantForm.transform(({ scope, recipient }) => ({
            organization_id: scope === 'organization' ? Number(recipient) : null,
            project_id: scope === 'project' ? Number(recipient) : null,
        }));
        grantForm.post(base + '/grants', { preserveScroll: true, onSuccess: () => grantForm.reset('recipient') });
    }

    return (
        <AdminLayout
            title={cluster.name}
            description={scopeNames[cluster.scope] + ' · ' + cluster.owner}
            breadcrumbs={[
                { label: 'Admin', href: '/admin' },
                { label: 'Infrastructure', href: '/admin/infrastructure' },
                { label: cluster.name },
            ]}
        >
            <div className="space-y-6">
                {invitation && (
                    <Enrollment
                        key={invitation.token}
                        invitation={invitation}
                        node={nodes.find((node) => node.id === invitation.nodeId)}
                    />
                )}
                <div className="grid items-start gap-6 xl:grid-cols-[minmax(0,1fr)_300px]">
                    <section className="space-y-3" aria-labelledby="nodes">
                        <div>
                            <h2 id="nodes" className="font-semibold text-ink">
                                Nodes
                            </h2>
                            <p className="mt-1 text-sm text-muted">
                                A check-in confirms the node’s connection, not workload readiness.
                            </p>
                        </div>
                        {!canIssueInvitation && (
                            <p className="rounded-lg bg-warning-bg px-4 py-3 text-sm text-warning-text">
                                Configure an HTTPS application URL before issuing invitations. Local loopback
                                development is supported.
                            </p>
                        )}
                        <div className="rounded-xl bg-surface p-2">
                            {nodes.length === 0 ? (
                                <p className="px-3.5 py-5 text-sm text-muted">No nodes are registered.</p>
                            ) : (
                                <ul className="space-y-1">
                                    {nodes.map((node) => (
                                        <li
                                            key={node.id}
                                            className="flex flex-wrap items-center justify-between gap-3 rounded-lg px-3.5 py-3"
                                        >
                                            <div>
                                                <div className="flex flex-wrap items-center gap-2">
                                                    <p className="wrap-anywhere text-sm font-semibold text-ink">
                                                        {node.name}
                                                    </p>
                                                    <span
                                                        className={
                                                            'rounded-md px-2 py-0.5 text-xs ' + statuses[node.status][1]
                                                        }
                                                    >
                                                        {statuses[node.status][0]}
                                                    </span>
                                                </div>
                                                <p className="mt-1 text-xs text-muted">
                                                    {node.architecture} ·{' '}
                                                    {node.lastSeenAt
                                                        ? 'Last seen ' + formatAdminDate(node.lastSeenAt)
                                                        : 'No check-in yet'}
                                                </p>
                                                {node.credentialExpiresAt && (
                                                    <p className="mt-0.5 text-xs text-muted">
                                                        Credential expires {formatAdminDate(node.credentialExpiresAt)}
                                                    </p>
                                                )}
                                            </div>
                                            <div className="flex flex-wrap gap-2">
                                                <button
                                                    type="button"
                                                    className={secondary}
                                                    disabled={action.processing || !canIssueInvitation}
                                                    aria-label={'Issue invitation for ' + node.name}
                                                    onClick={() =>
                                                        action.post(base + '/nodes/' + node.id + '/invitation', {
                                                            preserveScroll: false,
                                                        })
                                                    }
                                                >
                                                    Issue invitation
                                                </button>
                                                {node.status !== 'revoked' && node.status !== 'not_enrolled' && (
                                                    <button
                                                        type="button"
                                                        className={secondary}
                                                        disabled={action.processing}
                                                        aria-label={'Revoke access for ' + node.name}
                                                        onClick={() => {
                                                            if (
                                                                window.confirm(
                                                                    'Revoke ' +
                                                                        node.name +
                                                                        ' and cancel any pending invitation?',
                                                                )
                                                            ) {
                                                                action.delete(
                                                                    base + '/nodes/' + node.id + '/credential',
                                                                    { preserveScroll: true },
                                                                );
                                                            }
                                                        }}
                                                    >
                                                        Revoke
                                                    </button>
                                                )}
                                            </div>
                                            <ResourceUsage metrics={node.resources} />
                                        </li>
                                    ))}
                                </ul>
                            )}
                        </div>
                    </section>
                    <form aria-labelledby="add-node" onSubmit={addNode} className="space-y-3 rounded-xl bg-surface p-5">
                        <h2 id="add-node" className="font-semibold text-ink">
                            Add a prepared node
                        </h2>
                        <div className="space-y-1.5">
                            <label htmlFor="node-name" className="block text-sm font-medium text-ink">
                                Node name
                            </label>
                            <input
                                id="node-name"
                                className={input}
                                required
                                maxLength={63}
                                value={nodeForm.data.name}
                                onChange={(event) => nodeForm.setData('name', event.target.value)}
                                placeholder="worker-01"
                            />
                            <FormError message={nodeForm.errors.name} />
                        </div>
                        <div className="space-y-1.5">
                            <label htmlFor="arch" className="block text-sm font-medium text-ink">
                                Architecture
                            </label>
                            <AppSelect
                                id="arch"
                                options={architectureOptions}
                                value={nodeForm.data.architecture}
                                onValueChange={(value) => nodeForm.setData('architecture', value)}
                            />
                            <FormError message={nodeForm.errors.architecture} />
                        </div>
                        <button
                            type="submit"
                            className={primary}
                            disabled={nodeForm.processing || !nodeForm.data.name.trim()}
                        >
                            Add node
                        </button>
                    </form>
                </div>

                <section aria-labelledby="access-heading" className="space-y-3">
                    <h2 id="access-heading" className="font-semibold text-ink">
                        Placement access
                    </h2>
                    {recipients ? (
                        <div className="grid items-start gap-4 lg:grid-cols-2">
                            <div className="rounded-xl bg-surface p-2">
                                {grants.length === 0 ? (
                                    <p className="px-3.5 py-4 text-sm text-muted">
                                        No project or organization has access to this shared cluster.
                                    </p>
                                ) : (
                                    <ul className="space-y-1">
                                        {grants.map((grant) => (
                                            <li
                                                key={grant.id}
                                                className="flex flex-wrap items-center justify-between gap-2 rounded-lg px-3.5 py-2"
                                            >
                                                <span className="wrap-anywhere text-sm text-ink">
                                                    <span className="text-muted">{grant.scope}</span> · {grant.name}
                                                </span>
                                                <button
                                                    type="button"
                                                    className={secondary}
                                                    disabled={action.processing}
                                                    aria-label={'Remove placement access for ' + grant.name}
                                                    onClick={() =>
                                                        action.delete(base + '/grants/' + grant.id, {
                                                            preserveScroll: true,
                                                        })
                                                    }
                                                >
                                                    Remove
                                                </button>
                                            </li>
                                        ))}
                                    </ul>
                                )}
                            </div>
                            <form onSubmit={addGrant} className="space-y-3 rounded-xl bg-surface p-4">
                                <div className="grid gap-3 sm:grid-cols-2">
                                    <div className="space-y-1">
                                        <label htmlFor="grant-scope" className="block text-sm font-medium text-ink">
                                            Grant to
                                        </label>
                                        <AppSelect
                                            id="grant-scope"
                                            value={grantForm.data.scope}
                                            options={[
                                                { value: 'organization', label: 'Organization' },
                                                { value: 'project', label: 'Project' },
                                            ]}
                                            onValueChange={(scope) => grantForm.setData({ scope, recipient: '' })}
                                        />
                                    </div>
                                    <div className="space-y-1">
                                        <label htmlFor="grant-recipient" className="block text-sm font-medium text-ink">
                                            Recipient
                                        </label>
                                        <AppSelect
                                            id="grant-recipient"
                                            value={grantForm.data.recipient}
                                            options={choices(
                                                grantForm.data.scope === 'organization'
                                                    ? recipients.organizations
                                                    : recipients.projects,
                                            )}
                                            onValueChange={(value) => grantForm.setData('recipient', value)}
                                        />
                                    </div>
                                </div>
                                <FormError
                                    message={
                                        grantForm.errors.recipient ??
                                        (grantForm.errors as Record<string, string>).project_id
                                    }
                                />
                                <button
                                    type="submit"
                                    className={primary}
                                    disabled={grantForm.processing || !grantForm.data.recipient}
                                >
                                    Grant access
                                </button>
                            </form>
                        </div>
                    ) : (
                        <p className="rounded-xl bg-surface p-4 text-sm text-muted">
                            This is a dedicated cluster. Only its owner’s eligible projects can use it.
                        </p>
                    )}
                </section>

                <section aria-labelledby="activity" className="space-y-3">
                    <h2 id="activity" className="font-semibold text-ink">
                        Recent activity
                    </h2>
                    <ul className="space-y-1 rounded-xl bg-surface p-2">
                        {events.map((event) => (
                            <li
                                key={event.id}
                                className="flex flex-wrap justify-between gap-2 rounded-lg px-3.5 py-2 text-sm"
                            >
                                <span className="text-ink">
                                    {eventLabels[event.event] ?? event.event}
                                    {event.detail && <span className="text-muted"> · {event.detail}</span>}
                                </span>
                                <span className="text-xs text-muted">
                                    {event.actorId !== null ? 'User #' + event.actorId + ' · ' : ''}
                                    {formatAdminDate(event.occurredAt)}
                                </span>
                            </li>
                        ))}
                    </ul>
                </section>
            </div>
        </AdminLayout>
    );
}
