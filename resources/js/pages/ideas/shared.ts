export interface Scope {
    organizationId: number | null;
    projectId: number | null;
    label: string;
}

export interface Choice {
    id: number;
    label: string;
}

export interface Options {
    organizations: Choice[];
    projects: Choice[];
}

export const kinds = [
    { value: 'idea', label: 'Idea' },
    { value: 'bug', label: 'Bug report' },
    { value: 'feature', label: 'Feature request' },
    { value: 'feedback', label: 'Feedback' },
];

export const decisions = [
    { value: 'open', label: 'Needs triage' },
    { value: 'accepted', label: 'Accepted' },
    { value: 'deferred', label: 'Revisit later' },
    { value: 'declined', label: 'Declined' },
    { value: 'done', label: 'Done' },
];

export const taskStatuses = [
    { value: 'todo', label: 'To do' },
    { value: 'in_progress', label: 'In progress' },
    { value: 'done', label: 'Done' },
];

export function statusLabel(value: string) {
    return decisions.find((item) => item.value === value)?.label ?? value;
}

export function kindLabel(value: string) {
    return kinds.find((item) => item.value === value)?.label ?? value;
}

export function scopeKey(scope: Scope) {
    if (scope.projectId !== null) return 'project:' + scope.projectId;
    if (scope.organizationId !== null) return 'organization:' + scope.organizationId;
    return 'global';
}

export function scopeFields(value: string) {
    const [kind, id] = value.split(':');
    return {
        organization_id: kind === 'organization' ? Number(id) : null,
        project_id: kind === 'project' ? Number(id) : null,
    };
}

export function inboxQuery(scope: Scope) {
    return scope.projectId !== null
        ? '?project=' + scope.projectId
        : scope.organizationId !== null
          ? '?organization=' + scope.organizationId
          : '';
}

export function scopeChoices(options: Options, globalLabel: string) {
    return [
        { value: 'global', label: globalLabel },
        ...options.organizations.map(({ id, label }) => ({ value: 'organization:' + id, label })),
        ...options.projects.map(({ id, label }) => ({ value: 'project:' + id, label })),
    ];
}

export const primaryButton =
    'rounded-lg bg-brand px-4 py-2 text-sm font-semibold text-brand-foreground hover:bg-brand-hover disabled:opacity-60';
export const secondaryButton =
    'rounded-lg bg-subtle px-3 py-2 text-sm font-medium text-ink hover:bg-ink/10 disabled:opacity-60';
export const field =
    'w-full min-w-0 rounded-lg bg-input px-3 py-2 text-sm focus-visible:outline-2 focus-visible:outline-brand';
