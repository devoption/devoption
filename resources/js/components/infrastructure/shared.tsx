import type { AppSelect } from '../AppSelect';

export type ClusterScope = 'shared' | 'organization' | 'project';
export type Architecture = 'x86_64' | 'aarch64';
export type NodeStatus = 'not_enrolled' | 'invited' | 'connected' | 'offline' | 'expired' | 'revoked';

export type Recipient = { id: number; label: string };
export type Recipients = { organizations: Recipient[]; projects: Recipient[] };

export interface Target {
    id: number;
    name: string;
    scope: ClusterScope;
    nodeCount: number;
    connectedCount: number;
}

export const primary =
    'inline-flex items-center rounded-lg bg-brand px-3.5 py-2 text-sm font-semibold text-brand-foreground transition hover:bg-brand-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand disabled:opacity-50';
export const secondary =
    'inline-flex items-center rounded-lg bg-subtle px-3.5 py-2 text-sm font-medium text-ink transition hover:bg-ink/10 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand disabled:opacity-50';
export const input =
    'w-full rounded-lg bg-input px-3.5 py-2 text-base text-ink outline-none focus:ring-2 focus:ring-brand/50';

export const scopeNames: Record<ClusterScope, string> = {
    shared: 'Shared',
    organization: 'Dedicated to an organization',
    project: 'Dedicated to a project',
};

export const statuses: Record<NodeStatus, [string, string]> = {
    connected: ['Connected', 'bg-success-bg text-success-text'],
    invited: ['Invited', 'bg-brand-subtle text-brand'],
    not_enrolled: ['Not enrolled', 'bg-subtle text-muted'],
    offline: ['No recent check-in', 'bg-warning-bg text-warning-text'],
    expired: ['Credential expired', 'bg-warning-bg text-warning-text'],
    revoked: ['Revoked', 'bg-subtle text-muted'],
};

export function choices(recipients: Recipient[]): React.ComponentProps<typeof AppSelect<string>>['options'] {
    return recipients.map(({ id, label }) => ({ value: String(id), label }));
}

export function FormError({ message }: { message?: string }) {
    return message ? (
        <p role="alert" className="text-sm text-danger">
            {message}
        </p>
    ) : null;
}
