import { Form, Link, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { AppSelect } from './AppSelect';
import { formatObservationTime } from './admin/types';

interface DeploymentTarget {
    id: number;
    name: string;
    available: boolean;
    reason: string | null;
}

interface DeploymentRun {
    id: number;
    target: string;
    digest: string;
    status: string;
    diagnostic: string | null;
    updatedAt: string;
    node: string | null;
    architecture: string | null;
    pipelineId: number;
    health: 'healthy' | 'unhealthy' | 'stale' | 'unobserved' | 'historical';
    observedAt: string | null;
    endpoint: string | null;
    logs: string | null;
}

export interface DeploymentDetails {
    repositoryId: number;
    signed: boolean;
    targets: DeploymentTarget[];
    runs: DeploymentRun[];
}

const outcomes: Record<string, string> = {
    starting: 'Node claimed the signed release and is checking startup.',
    healthy: 'Application passed its startup and endpoint health checks.',
    profile_missing: 'The node does not have a valid local configuration for this application.',
    invalid_bundle: 'The node could not verify or unpack the signed application bundle.',
    startup_failed: 'The candidate did not pass its startup health check. The current version was not replaced.',
    switch_failed: 'The candidate could not take over the application endpoint.',
    placement_changed: 'The node or its deployment access is no longer eligible.',
};

const labels: Record<string, string> = {
    queued: 'Queued',
    running: 'Starting',
    succeeded: 'Started',
    failed: 'Failed',
};

const healthLabels: Record<DeploymentRun['health'], string> = {
    healthy: 'Healthy',
    unhealthy: 'Unhealthy',
    stale: 'Health report is stale',
    unobserved: 'Awaiting health report',
    historical: 'Previously deployed',
};

function DeploymentEntry({ run, repositoryUrl }: { run: DeploymentRun; repositoryUrl: string }) {
    return (
        <li className="space-y-3 rounded-lg bg-subtle/65 p-4 text-sm">
            <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                    <p className="font-semibold">
                        {run.target}{' '}
                        <span className="font-normal text-muted">· {labels[run.status] ?? run.status}</span>
                    </p>
                    {run.status === 'succeeded' && (
                        <span
                            className={
                                run.health === 'healthy'
                                    ? 'text-success-text'
                                    : run.health === 'unhealthy'
                                      ? 'text-danger-text'
                                      : 'text-muted'
                            }
                        >
                            {healthLabels[run.health]}
                        </span>
                    )}
                </div>
                {run.endpoint && (
                    <a
                        href={run.endpoint}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="rounded-lg bg-brand px-3 py-2 text-sm font-semibold text-brand-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
                    >
                        Open deployed app <span aria-hidden="true">↗</span>
                    </a>
                )}
            </div>
            <dl className="grid gap-x-5 gap-y-2 sm:grid-cols-3">
                <div>
                    <dt className="text-xs text-muted">Node</dt>
                    <dd>
                        {run.node ?? 'Unavailable'}
                        {run.architecture && <span className="text-muted"> · {run.architecture}</span>}
                    </dd>
                </div>
                <div>
                    <dt className="text-xs text-muted">Source</dt>
                    <dd>
                        <Link
                            className="text-brand hover:underline"
                            href={repositoryUrl + '/-/pipelines/' + run.pipelineId}
                        >
                            Pipeline #{run.pipelineId}
                        </Link>
                    </dd>
                </div>
                <div>
                    <dt className="text-xs text-muted">Deployment updated</dt>
                    <dd>
                        <time dateTime={run.updatedAt}>{formatObservationTime(run.updatedAt)}</time>
                    </dd>
                </div>
            </dl>
            <p className="mt-1 break-all font-mono text-xs text-muted">
                #{run.id} · sha256:{run.digest}
            </p>
            {run.status !== 'succeeded' && (
                <p className="text-muted">
                    {run.diagnostic ? outcomes[run.diagnostic] : 'Waiting for the assigned node.'}
                </p>
            )}
            {run.observedAt && (
                <p className="text-xs text-muted">
                    Last observed <time dateTime={run.observedAt}>{formatObservationTime(run.observedAt)}</time>
                </p>
            )}
            {run.status === 'succeeded' && (
                <details className="rounded-lg bg-surface p-3">
                    <summary className="cursor-pointer text-sm font-medium">Application logs</summary>
                    {run.logs ? (
                        <pre className="mt-2 max-h-72 overflow-auto whitespace-pre-wrap break-words font-mono text-xs leading-5 text-ink">
                            {run.logs}
                        </pre>
                    ) : (
                        <p className="mt-2 text-xs text-muted">
                            {run.logs === null
                                ? 'No log output has been shared by the node.'
                                : 'The application has not written any logs for its current service invocation.'}
                        </p>
                    )}
                </details>
            )}
        </li>
    );
}

export function ReleaseDeployments({
    releaseUrl,
    repositoryUrl,
    details,
}: {
    releaseUrl: string;
    repositoryUrl: string;
    details: DeploymentDetails;
}) {
    const [target, setTarget] = useState('');
    const pending = details.runs.some(({ status }) => status === 'queued' || status === 'running');
    const hasSuccessful = details.runs.some(({ status }) => status === 'succeeded');
    useEffect(() => {
        if (!pending && !hasSuccessful) return;
        const timer = window.setInterval(
            () => {
                if (document.visibilityState === 'visible') router.reload({ only: ['deployments'] });
            },
            pending ? 4000 : 15000,
        );
        return () => window.clearInterval(timer);
    }, [pending, hasSuccessful]);

    const options = details.targets.map(({ id, name, available, reason }) => ({
        value: String(id),
        label: available ? name : name + (reason ? ` (${reason})` : ''),
        disabled: !available,
    }));

    return (
        <section className="space-y-4 rounded-xl bg-surface p-5 sm:p-6" aria-labelledby="release-deployments">
            <div>
                <h2 id="release-deployments" className="text-base font-semibold">
                    Deployments
                </h2>
                <p className="mt-1 text-sm text-muted">Deploy this exact signed release without rebuilding it.</p>
                <p className="mt-1 text-xs text-muted">Node configuration uses repository #{details.repositoryId}.</p>
            </div>
            {!details.signed ? (
                <p className="text-sm text-muted">This release does not contain a signed application bundle.</p>
            ) : options.some((option) => !option.disabled) ? (
                <Form action={releaseUrl + '/deployments'} method="post" options={{ preserveScroll: true }}>
                    {({ errors, processing }) => (
                        <div className="space-y-2">
                            <label htmlFor="deploy-cluster" className="block text-sm font-medium">
                                Target cluster
                            </label>
                            <div className="flex flex-wrap items-center gap-3">
                                <AppSelect
                                    id="deploy-cluster"
                                    name="cluster_id"
                                    options={options}
                                    placeholder="Choose a cluster"
                                    value={target}
                                    onValueChange={setTarget}
                                    aria-invalid={Boolean(errors.cluster_id)}
                                    disabled={processing}
                                />
                                <button
                                    type="submit"
                                    disabled={
                                        processing ||
                                        !options.some((option) => option.value === target && !option.disabled)
                                    }
                                    className="rounded-lg bg-brand px-4 py-2 text-sm font-semibold text-brand-ink disabled:opacity-50"
                                >
                                    {processing ? 'Queuing…' : 'Deploy release'}
                                </button>
                            </div>
                            {errors.cluster_id && <p className="text-sm text-danger-text">{errors.cluster_id}</p>}
                        </div>
                    )}
                </Form>
            ) : (
                <div className="space-y-1 text-sm text-muted">
                    <p>No target is ready for this release.</p>
                    {options.map((option) => (
                        <p key={option.value}>{option.label}</p>
                    ))}
                </div>
            )}
            {details.runs.length > 0 && (
                <ol className="space-y-2" aria-live={pending ? 'polite' : 'off'}>
                    {details.runs.map((run) => (
                        <DeploymentEntry key={run.id} run={run} repositoryUrl={repositoryUrl} />
                    ))}
                </ol>
            )}
        </section>
    );
}
