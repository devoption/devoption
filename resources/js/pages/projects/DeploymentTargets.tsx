import { AppLayout } from '../../layouts/AppLayout';
import { type Target, scopeNames } from '../../components/infrastructure/shared';

export default function DeploymentTargets({
    projectName,
    projectUrl,
    targets,
}: {
    projectName: string;
    projectUrl: string;
    targets: Target[];
}) {
    return (
        <AppLayout
            title="Deployment targets"
            description="Clusters this project is permitted to use. Start a deployment from a signed application release."
            breadcrumbs={[
                { label: 'Dashboard', href: '/dashboard' },
                { label: projectName, href: projectUrl },
                { label: 'Deployment targets' },
            ]}
        >
            {targets.length ? (
                <ul aria-label="Eligible clusters" className="max-w-4xl space-y-1 rounded-xl bg-surface p-2">
                    {targets.map((cluster) => (
                        <li key={cluster.id} className="flex flex-wrap justify-between gap-3 rounded-lg px-4 py-3">
                            <div>
                                <p className="font-semibold text-ink">{cluster.name}</p>
                                <p className="text-sm text-muted">{scopeNames[cluster.scope]}</p>
                            </div>
                            <span className="rounded-md bg-canvas px-2.5 py-1 text-sm text-muted">
                                {cluster.connectedCount} of {cluster.nodeCount} nodes connected
                            </span>
                        </li>
                    ))}
                </ul>
            ) : (
                <section className="max-w-4xl rounded-xl bg-surface p-7">
                    <h2 className="font-semibold text-ink">No eligible clusters</h2>
                    <p className="mt-1 text-sm text-muted">
                        A platform administrator can grant this project access to a shared cluster or set up a dedicated
                        one.
                    </p>
                </section>
            )}
        </AppLayout>
    );
}
