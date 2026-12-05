import { Link, router } from '@inertiajs/react';

import { AppSelect } from '../../components/AppSelect';
import { formatAdminDate } from '../../components/admin/types';
import { AppLayout } from '../../layouts/AppLayout';
import {
    decisions,
    inboxQuery,
    kindLabel,
    type Options,
    primaryButton,
    type Scope,
    scopeChoices,
    scopeFields,
    scopeKey,
    secondaryButton,
    statusLabel,
} from './shared';

interface Entry {
    id: number;
    title: string;
    kind: string;
    status: string;
    scopeLabel: string;
    source: 'internal' | 'product';
    createdAt: string;
}

const filters = [{ value: 'active', label: 'Active ideas' }, ...decisions, { value: 'all', label: 'All decisions' }];

export default function IdeasIndex({
    ideas,
    scope,
    options,
    status,
    older,
    before,
    canManageFeedback,
    returnUrl,
}: {
    ideas: Entry[];
    scope: Scope;
    options: Options;
    status: string;
    older: number | null;
    before: number | null;
    canManageFeedback: boolean;
    returnUrl: string | null;
}) {
    const statusQuery = (value: string, destination: Scope = scope, cursor?: number) => {
        const params = new URLSearchParams(inboxQuery(destination));
        if (value !== 'active') params.set('status', value);
        if (cursor !== undefined) params.set('before', String(cursor));
        return params.size ? '/ideas?' + params.toString() : '/ideas';
    };
    return (
        <AppLayout
            title="Ideas"
            description="Triage feedback, weigh ideas, and turn the ones worth doing into tasks."
            breadcrumbs={[
                { label: 'Dashboard', href: '/dashboard' },
                { label: 'Ideas', href: returnUrl ? '/ideas' : undefined },
                ...(returnUrl ? [{ label: scope.label, href: returnUrl }] : []),
            ]}
            actions={
                <>
                    {canManageFeedback && scope.projectId !== null && (
                        <Link href={'/ideas/feedback-keys/' + scope.projectId} className={secondaryButton}>
                            Feedback keys
                        </Link>
                    )}
                    <Link href={'/ideas/new' + inboxQuery(scope)} className={primaryButton}>
                        New idea
                    </Link>
                </>
            }
        >
            <div className="space-y-4">
                <div className="flex flex-wrap gap-2">
                    <AppSelect
                        aria-label="Filter scope"
                        value={scopeKey(scope)}
                        options={scopeChoices(options, 'All visible scopes')}
                        onValueChange={(value) => {
                            const next = scopeFields(value);
                            router.get(
                                statusQuery(status, {
                                    organizationId: next.organization_id,
                                    projectId: next.project_id,
                                    label: '',
                                }),
                            );
                        }}
                        size="compact"
                        tone="surface"
                    />
                    <AppSelect
                        aria-label="Filter status"
                        value={status}
                        options={filters}
                        onValueChange={(value) => router.get(statusQuery(value))}
                        size="compact"
                        tone="surface"
                    />
                </div>
                {ideas.length ? (
                    <ul aria-label="Ideas inbox" className="space-y-1 rounded-xl bg-surface p-2">
                        {ideas.map((idea) => (
                            <li key={idea.id}>
                                <Link
                                    href={'/ideas/' + idea.id}
                                    className="group flex flex-wrap justify-between gap-2 rounded-lg px-4 py-3 hover:bg-subtle focus-visible:outline-2 focus-visible:outline-brand"
                                >
                                    <div className="min-w-0 space-y-1">
                                        <p className="text-sm font-semibold wrap-anywhere group-hover:text-brand">
                                            {idea.title}
                                        </p>
                                        <p className="text-xs wrap-anywhere text-muted">
                                            {kindLabel(idea.kind)} · {idea.scopeLabel}
                                            {idea.source === 'product' && ' · Product feedback'}
                                        </p>
                                    </div>
                                    <span className="flex flex-wrap items-center gap-2 text-xs text-muted">
                                        {formatAdminDate(idea.createdAt)}{' '}
                                        <span className="rounded-md bg-canvas px-2 py-1">
                                            {statusLabel(idea.status)}
                                        </span>
                                    </span>
                                </Link>
                            </li>
                        ))}
                    </ul>
                ) : (
                    <section className="rounded-xl bg-surface px-5 py-9 text-center">
                        <h2 className="font-semibold">No ideas match this view</h2>
                        <p className="mt-1 text-sm text-muted">Try another scope or decision, or create a new idea.</p>
                    </section>
                )}
                <div className="flex gap-4 text-sm font-medium text-brand">
                    {before && (
                        <Link href={statusQuery(status)} className="hover:underline">
                            Newest ideas
                        </Link>
                    )}
                    {older && (
                        <Link href={statusQuery(status, scope, older)} className="hover:underline">
                            Older ideas
                        </Link>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}
