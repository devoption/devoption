import { AppLayout } from '../../layouts/AppLayout';
import { IdeaForm } from './IdeaForm';
import type { Options, Scope } from './shared';

export default function CreateIdea({
    scope,
    options,
    returnUrl,
}: {
    scope: Scope;
    options: Options;
    returnUrl: string;
}) {
    return (
        <AppLayout
            title="New idea"
            description="Capture a request now. You can route it to a project later."
            breadcrumbs={[
                { label: 'Dashboard', href: '/dashboard' },
                { label: 'Ideas', href: returnUrl },
                { label: 'New' },
            ]}
        >
            <div className="max-w-3xl rounded-xl bg-surface p-5 sm:p-6">
                <IdeaForm scope={scope} options={options} />
            </div>
        </AppLayout>
    );
}
