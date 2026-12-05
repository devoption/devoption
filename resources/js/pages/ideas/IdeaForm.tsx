import { useForm } from '@inertiajs/react';
import { type FormEvent, useId } from 'react';

import { AppSelect } from '../../components/AppSelect';
import {
    decisions,
    field,
    kinds,
    type Options,
    primaryButton,
    type Scope,
    scopeChoices,
    scopeFields,
    scopeKey,
} from './shared';

interface Existing {
    id: number;
    title: string;
    description: string | null;
    kind: string;
    status: string;
    decisionNote: string | null;
}

export function IdeaForm({ scope, options, idea }: { scope: Scope; options: Options; idea?: Existing }) {
    const prefix = useId();
    const form = useForm({
        title: idea?.title ?? '',
        description: idea?.description ?? '',
        kind: idea?.kind ?? 'idea',
        status: idea?.status ?? 'open',
        decision_note: idea?.decisionNote ?? '',
        ...scopeFields(scopeKey(scope)),
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (idea) form.put('/ideas/' + idea.id, { preserveScroll: true });
        else form.post('/ideas');
    }

    return (
        <form onSubmit={submit} className="space-y-4">
            <div className="space-y-1.5">
                <label htmlFor={prefix + '-title'} className="block text-sm font-medium">
                    Title
                </label>
                <input
                    id={prefix + '-title'}
                    autoComplete="off"
                    required
                    maxLength={160}
                    value={form.data.title}
                    onChange={(event) => form.setData('title', event.target.value)}
                    className={field}
                />
                <FieldError value={form.errors.title} />
            </div>
            <div className="grid gap-4 sm:grid-cols-2">
                <div className="min-w-0 space-y-1.5">
                    <label htmlFor={prefix + '-type'} className="block text-sm font-medium">
                        Type
                    </label>
                    <AppSelect
                        id={prefix + '-type'}
                        aria-label="Type"
                        value={form.data.kind}
                        options={kinds}
                        onValueChange={(kind) => form.setData('kind', kind)}
                        className="w-full"
                    />
                    <FieldError value={form.errors.kind} />
                </div>
                <div className="min-w-0 space-y-1.5">
                    <label htmlFor={prefix + '-scope'} className="block text-sm font-medium">
                        Scope
                    </label>
                    <AppSelect
                        id={prefix + '-scope'}
                        aria-label="Scope"
                        value={scopeKey({
                            organizationId: form.data.organization_id,
                            projectId: form.data.project_id,
                            label: '',
                        })}
                        options={scopeChoices(options, 'Global · All approved users')}
                        onValueChange={(value) => form.setData((data) => ({ ...data, ...scopeFields(value) }))}
                        className="w-full"
                    />
                    <FieldError value={form.errors.project_id || form.errors.organization_id} />
                </div>
            </div>
            <div className="space-y-1.5">
                <label htmlFor={prefix + '-description'} className="block text-sm font-medium">
                    Description <span className="font-normal text-muted">(optional)</span>
                </label>
                <textarea
                    id={prefix + '-description'}
                    value={form.data.description}
                    rows={5}
                    maxLength={8000}
                    onChange={(event) => form.setData('description', event.target.value)}
                    className={field}
                />
                <FieldError value={form.errors.description} />
            </div>
            {idea && (
                <div className="grid gap-4 sm:grid-cols-2">
                    <div className="min-w-0 space-y-1.5">
                        <label htmlFor={prefix + '-decision'} className="block text-sm font-medium">
                            Decision
                        </label>
                        <AppSelect
                            id={prefix + '-decision'}
                            aria-label="Decision"
                            value={form.data.status}
                            options={decisions}
                            onValueChange={(status) => form.setData('status', status)}
                            className="w-full"
                        />
                        {idea.status !== 'accepted' && form.data.status === 'accepted' && (
                            <p className="text-xs text-muted">Accepting makes you the idea’s owner.</p>
                        )}
                        <FieldError value={form.errors.status} />
                    </div>
                    <div className="min-w-0 space-y-1.5">
                        <label htmlFor={prefix + '-note'} className="block text-sm font-medium">
                            Decision note
                        </label>
                        <textarea
                            id={prefix + '-note'}
                            value={form.data.decision_note}
                            rows={2}
                            maxLength={2000}
                            onChange={(event) => form.setData('decision_note', event.target.value)}
                            className={field}
                        />
                        <FieldError value={form.errors.decision_note} />
                    </div>
                </div>
            )}
            <button type="submit" disabled={form.processing} className={primaryButton}>
                {form.processing ? 'Saving…' : idea ? 'Save changes' : 'Create idea'}
            </button>
        </form>
    );
}

export function FieldError({ value }: { value?: string }) {
    return value ? (
        <p role="alert" className="text-xs text-danger">
            {value}
        </p>
    ) : null;
}
