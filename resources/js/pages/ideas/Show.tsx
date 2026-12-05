import { useForm } from '@inertiajs/react';
import { type FormEvent, useId } from 'react';

import { AppSelect } from '../../components/AppSelect';
import { formatAdminDate } from '../../components/admin/types';
import { AppLayout } from '../../layouts/AppLayout';
import { FieldError, IdeaForm } from './IdeaForm';
import { field, kindLabel, type Options, type Scope, secondaryButton, statusLabel, taskStatuses } from './shared';

interface Idea {
    id: number;
    title: string;
    description: string | null;
    kind: string;
    status: string;
    decisionNote: string | null;
    source: 'internal' | 'product';
    author: string | null;
    owner: string | null;
    createdAt: string;
}

interface Argument {
    id: number;
    side: 'pro' | 'con';
    body: string;
    weight: number | null;
    author: string | null;
}

interface Person {
    id: number;
    name: string;
}

interface Task {
    id: number;
    title: string;
    status: string;
    assigneeId: number | null;
    assignee: string | null;
    canUpdate: boolean;
}

const weights = [
    { value: '', label: 'No weight' },
    ...[1, 2, 3, 4, 5].map((number) => ({ value: String(number), label: String(number) })),
];

function ArgumentForm({ url, side }: { url: string; side: 'pro' | 'con' }) {
    const id = useId();
    const label = side === 'pro' ? 'Pro' : 'Con';
    const form = useForm({ side, body: '', weight: null as number | null });
    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.post(url, { preserveScroll: true, onSuccess: () => form.reset() });
    }
    return (
        <form onSubmit={submit} className="space-y-2">
            <label htmlFor={id} className="text-xs font-medium text-muted">
                Add a {label.toLowerCase()}
            </label>
            <textarea
                id={id}
                required
                rows={2}
                value={form.data.body}
                maxLength={2000}
                className={field}
                onChange={(event) => form.setData('body', event.target.value)}
            />
            <FieldError value={form.errors.body || form.errors.side} />
            <div className="flex flex-wrap items-center justify-between gap-2">
                <AppSelect
                    aria-label={label + ' weight'}
                    value={form.data.weight?.toString() ?? ''}
                    options={weights}
                    onValueChange={(weight) => form.setData('weight', weight ? Number(weight) : null)}
                    size="compact"
                />
                <button type="submit" className={secondaryButton} disabled={form.processing}>
                    Add {label.toLowerCase()}
                </button>
            </div>
            <FieldError value={form.errors.weight} />
        </form>
    );
}

function Arguments({ url, entries }: { url: string; entries: Argument[] }) {
    return (
        <section aria-label="Pros and cons" className="space-y-4 rounded-xl bg-surface p-5">
            <div>
                <h2 className="font-semibold">Pros and cons</h2>
                <p className="text-xs text-muted">
                    Add context, or give a factor a weight from 1–5 to compare its importance.
                </p>
            </div>
            <div className="grid gap-5 sm:grid-cols-2">
                {(['pro', 'con'] as const).map((side) => {
                    const items = entries.filter((item) => item.side === side);
                    const score = items.reduce((sum, item) => sum + (item.weight ?? 0), 0);
                    return (
                        <div key={side} className="min-w-0 space-y-3">
                            <div className="flex items-center justify-between gap-2">
                                <h3
                                    className={
                                        'text-sm font-semibold ' +
                                        (side === 'pro' ? 'text-success-text' : 'text-warning-text')
                                    }
                                >
                                    {side === 'pro' ? 'Pros' : 'Cons'}
                                </h3>
                                <span className="text-xs text-muted">
                                    {items.length} · Weight {score}
                                </span>
                            </div>
                            {items.length > 0 && (
                                <ul className="space-y-2">
                                    {items.map((item) => (
                                        <li key={item.id} className="space-y-1 rounded-lg bg-canvas/70 px-3 py-2">
                                            <p className="text-sm wrap-anywhere whitespace-pre-wrap">{item.body}</p>
                                            <p className="text-xs text-muted">
                                                {item.author ?? 'Former user'}
                                                {item.weight !== null && ' · Weight ' + item.weight}
                                            </p>
                                        </li>
                                    ))}
                                </ul>
                            )}
                            <ArgumentForm url={url} side={side} />
                        </div>
                    );
                })}
            </div>
        </section>
    );
}

function assigneeOptions(assignees: Person[]) {
    return [
        { value: '', label: 'Unassigned' },
        ...assignees.map((user) => ({ value: String(user.id), label: user.name })),
    ];
}

function TaskRow({
    task,
    base,
    canManage,
    assignees,
}: {
    task: Task;
    base: string;
    canManage: boolean;
    assignees: Person[];
}) {
    const form = useForm({ status: task.status, assignee_id: task.assigneeId });
    const choices = assigneeOptions(assignees);
    if (task.assigneeId !== null && !choices.some((choice) => choice.value === String(task.assigneeId))) {
        choices.push({ value: String(task.assigneeId), label: task.assignee ?? 'Unavailable' });
    }
    return (
        <li className="space-y-2 rounded-lg bg-canvas/70 p-3">
            <div className="flex flex-wrap justify-between gap-2">
                <p className="text-sm font-medium wrap-anywhere">{task.title}</p>
                <span className="text-xs text-muted">
                    {task.assignee ?? 'Unassigned'} ·{' '}
                    {taskStatuses.find((status) => status.value === task.status)?.label}
                </span>
            </div>
            {task.canUpdate && (
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        form.patch(base + '/tasks/' + task.id, { preserveScroll: true });
                    }}
                    className="flex flex-wrap items-center gap-2"
                    aria-label={`Update ${task.title}`}
                >
                    <AppSelect
                        aria-label="Task status"
                        value={form.data.status}
                        options={taskStatuses}
                        onValueChange={(value) => form.setData('status', value)}
                        size="compact"
                    />
                    {canManage && (
                        <AppSelect
                            aria-label="Assignee"
                            value={form.data.assignee_id?.toString() ?? ''}
                            options={choices}
                            onValueChange={(value) => form.setData('assignee_id', value ? Number(value) : null)}
                            size="compact"
                        />
                    )}
                    <button
                        type="submit"
                        disabled={
                            form.processing ||
                            (form.data.status === task.status && form.data.assignee_id === task.assigneeId)
                        }
                        className="text-xs font-medium text-brand hover:underline disabled:text-muted"
                    >
                        Save task
                    </button>
                    <FieldError value={form.errors.status || form.errors.assignee_id} />
                </form>
            )}
        </li>
    );
}

function Tasks({
    base,
    tasks,
    canManage,
    assignees,
}: {
    base: string;
    tasks: Task[];
    canManage: boolean;
    assignees: Person[];
}) {
    const id = useId();
    const form = useForm({ title: '', assignee_id: null as number | null });
    return (
        <section aria-label="Tasks" className="space-y-3 rounded-xl bg-surface p-5">
            <div className="flex items-center justify-between gap-2">
                <h2 className="font-semibold">Tasks</h2>
                <span className="text-xs text-muted">
                    {tasks.filter((task) => task.status === 'done').length} of {tasks.length} done
                </span>
            </div>
            {tasks.length > 0 && (
                <ul className="space-y-2">
                    {tasks.map((task) => (
                        <TaskRow key={task.id} task={task} base={base} canManage={canManage} assignees={assignees} />
                    ))}
                </ul>
            )}
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post(base + '/tasks', { preserveScroll: true, onSuccess: () => form.reset() });
                }}
                className="space-y-2"
            >
                <label htmlFor={id} className="text-xs font-medium text-muted">
                    Task title
                </label>
                <input
                    id={id}
                    value={form.data.title}
                    maxLength={160}
                    required
                    className={field}
                    onChange={(event) => form.setData('title', event.target.value)}
                />
                <div className="flex flex-wrap gap-2">
                    {canManage && (
                        <AppSelect
                            aria-label="New task assignee"
                            value={form.data.assignee_id?.toString() ?? ''}
                            options={assigneeOptions(assignees)}
                            onValueChange={(value) => form.setData('assignee_id', value ? Number(value) : null)}
                            size="compact"
                        />
                    )}
                    <button type="submit" className={secondaryButton} disabled={form.processing}>
                        Add task
                    </button>
                </div>
                <FieldError value={form.errors.title || form.errors.assignee_id} />
            </form>
        </section>
    );
}

export default function ShowIdea({
    idea,
    scope,
    canManage,
    tasks,
    arguments: entries,
    options,
    assignees,
    returnUrl,
}: {
    idea: Idea;
    scope: Scope;
    canManage: boolean;
    tasks: Task[];
    arguments: Argument[];
    options: Options | null;
    assignees: Person[];
    returnUrl: string;
}) {
    const base = '/ideas/' + idea.id;
    return (
        <AppLayout
            title={idea.title}
            description={`${kindLabel(idea.kind)} · ${scope.label}`}
            breadcrumbs={[
                { label: 'Dashboard', href: '/dashboard' },
                { label: 'Ideas', href: returnUrl },
                { label: '#' + idea.id },
            ]}
        >
            <div className="space-y-4">
                <section aria-label="Idea details" className="space-y-3 rounded-xl bg-surface p-5">
                    <div className="flex flex-wrap items-center gap-3 text-xs text-muted">
                        <span className="rounded-md bg-brand-subtle px-2 py-1 font-medium text-brand">
                            {statusLabel(idea.status)}
                        </span>
                        <span>
                            {idea.source === 'product' ? 'Submitted by a product' : (idea.author ?? 'Internal idea')} ·{' '}
                            {formatAdminDate(idea.createdAt)}
                        </span>
                        {idea.owner && <span>Owner {idea.owner}</span>}
                    </div>
                    {idea.description && (
                        <p className="text-sm wrap-anywhere whitespace-pre-wrap">{idea.description}</p>
                    )}
                    {idea.decisionNote && (
                        <p className="text-sm wrap-anywhere whitespace-pre-wrap text-muted">
                            <strong className="text-ink">Decision</strong> · {idea.decisionNote}
                        </p>
                    )}
                    {canManage && options && (
                        <details className="rounded-lg bg-canvas/50 p-3">
                            <summary className="cursor-pointer text-sm font-medium text-brand">
                                Edit scope and decision
                            </summary>
                            <div className="mt-4">
                                <IdeaForm scope={scope} options={options} idea={idea} />
                            </div>
                        </details>
                    )}
                </section>
                <div className="grid items-start gap-4 xl:grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)]">
                    <Arguments url={base + '/arguments'} entries={entries} />
                    <Tasks base={base} tasks={tasks} assignees={assignees} canManage={canManage} />
                </div>
            </div>
        </AppLayout>
    );
}
