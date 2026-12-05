import { Link, useForm } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { PipelineReports } from '../../components/PipelineReports';

export interface Run {
    id: number;
    branch: string;
    commit: string;
    status: string;
    message: string | null;
    templateRevision: number;
}

interface Artifact {
    id: number;
    role: string;
    filename: string;
    digest: string;
}

export interface Selected {
    run: Run;
    artifacts: Artifact[];
    releases: { tag: string; releaseId: number }[];
}

interface Progress {
    jobs: { id: string; name: string; status: string }[];
    output: { job: string | null; text: string; clipped: boolean } | null;
    captureLimitReached: boolean;
}

interface RunProgress {
    selected: Selected;
    progress: Progress;
}

const isActive = (status: string) => status === 'queued' || status === 'running';

export function PipelineStatus({ value }: { value: string }) {
    const tone =
        value === 'passed'
            ? 'text-success-text'
            : value === 'failed'
              ? 'text-danger'
              : value === 'interrupted'
                ? 'text-warning-text'
                : value === 'running'
                  ? 'text-brand'
                  : 'text-muted';
    return (
        <span
            className={
                'inline-flex items-center gap-1.5 rounded-md bg-subtle px-2 py-1 text-xs font-medium capitalize ' + tone
            }
        >
            {value === 'running' && (
                <span aria-hidden="true" className="size-1.5 rounded-full bg-current motion-safe:animate-pulse" />
            )}
            {value}
        </span>
    );
}

function useRunProgress(url: string, job: string | null) {
    const [data, setData] = useState<RunProgress | null>(null);
    const [connection, setConnection] = useState<'loading' | 'connected' | 'retrying' | 'unavailable'>('loading');

    useEffect(() => {
        const controller = new AbortController();
        let timer: ReturnType<typeof setTimeout> | undefined;
        let requesting = false;
        let unavailable = false;
        let active = true;
        const endpoint = url + '/progress' + (job ? '?job=' + encodeURIComponent(job) : '');

        function schedule() {
            clearTimeout(timer);
            if (document.visibilityState !== 'hidden') void refresh();
        }

        async function refresh() {
            if (requesting || unavailable || controller.signal.aborted) return;
            requesting = true;
            clearTimeout(timer);
            let delay: number | undefined;

            try {
                const response = await fetch(endpoint, {
                    headers: { Accept: 'application/json' },
                    cache: 'no-store',
                    signal: controller.signal,
                });
                if (
                    response.redirected ||
                    [401, 403, 404].includes(response.status) ||
                    (response.ok && !response.headers.get('content-type')?.includes('application/json'))
                ) {
                    unavailable = true;
                    setConnection('unavailable');
                    return;
                }
                if (!response.ok) throw new Error('Pipeline progress unavailable');
                const next: RunProgress = await response.json();
                if (controller.signal.aborted) return;
                setData(next);
                setConnection('connected');
                active = isActive(next.selected.run.status);
                if (active) delay = document.visibilityState === 'hidden' ? 8000 : 2000;
            } catch {
                if (controller.signal.aborted) return;
                setConnection('retrying');
                delay = 5000;
            } finally {
                requesting = false;
                if (delay !== undefined && !controller.signal.aborted) timer = setTimeout(refresh, delay);
            }
        }

        void refresh();
        window.addEventListener('focus', schedule);
        document.addEventListener('visibilitychange', schedule);
        return () => {
            controller.abort();
            clearTimeout(timer);
            window.removeEventListener('focus', schedule);
            document.removeEventListener('visibilitychange', schedule);
        };
    }, [url, job]);

    return { data, connection };
}

export function PipelineRunDetails({
    initial,
    base,
    canRetry,
}: {
    initial: Selected;
    base: string;
    canRetry: boolean;
}) {
    const form = useForm({});
    const [job, setJob] = useState<string | null>(null);
    const [follow, setFollow] = useState(isActive(initial.run.status));
    const logRef = useRef<HTMLPreElement>(null);
    const url = base + '/-/pipelines/' + initial.run.id;
    const { data, connection } = useRunProgress(url, job);
    const { run, artifacts, releases } = data?.selected ?? initial;
    const progress = data?.progress;
    const output = progress?.output?.job === job ? progress.output : null;
    const jobName = progress?.jobs.find((candidate) => candidate.id === job)?.name;
    const archive = artifacts.find((artifact) => artifact.role === 'log');

    useEffect(() => {
        const log = logRef.current;
        if (log) log.scrollTop = 0;
    }, [job]);

    useEffect(() => {
        const log = logRef.current;
        if (follow && log) log.scrollTop = log.scrollHeight;
    }, [output?.text, follow]);

    function selectJob(next: string | null) {
        if (next === job) return;
        setFollow(isActive(run.status));
        setJob(next);
    }

    const logLabel = jobName ? jobName + ' output' : 'Run output';
    const logPlaceholder =
        connection === 'unavailable'
            ? 'Log access is no longer available.'
            : connection === 'loading' || (job && !output && jobName && connection === 'connected')
              ? 'Loading output…'
              : run.status === 'queued'
                ? 'Waiting for a worker…'
                : run.status === 'running'
                  ? 'Waiting for output…'
                  : 'No output was captured.';

    return (
        <div className="space-y-4">
            <section className="rounded-xl bg-surface p-5">
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div>
                        <h2 className="flex items-center gap-2 font-semibold">
                            Run #{run.id}
                            <span role="status">
                                <PipelineStatus value={run.status} />
                            </span>
                        </h2>
                        <p className="mt-2 font-mono text-xs wrap-anywhere text-muted">
                            {run.branch} · {run.commit} · template rev {run.templateRevision}
                        </p>
                    </div>
                    {canRetry && run.status === 'failed' && (
                        <button
                            type="button"
                            disabled={form.processing}
                            onClick={() => form.post(url + '/retry')}
                            className="rounded-lg bg-subtle px-3 py-2 text-sm font-medium hover:bg-ink/10 disabled:opacity-60"
                        >
                            Retry run
                        </button>
                    )}
                </div>
                {run.message && <p className="mt-3 text-sm text-muted">{run.message}</p>}
                {releases.length > 0 && (
                    <div className="mt-3 flex flex-wrap gap-2 text-sm">
                        Promoted to{' '}
                        {releases.map((release) => (
                            <Link
                                className="font-medium text-brand hover:underline"
                                key={release.releaseId}
                                href={base + '/-/releases/' + release.releaseId}
                            >
                                {release.tag}
                            </Link>
                        ))}
                    </div>
                )}
            </section>
            {!isActive(run.status) && (
                <section aria-label="Reports" className="space-y-3 rounded-xl bg-surface p-4">
                    <h3 className="font-semibold">Reports</h3>
                    <PipelineReports url={url + '/reports'} />
                </section>
            )}
            <section
                aria-label="Pipeline execution"
                className="grid gap-4 rounded-xl bg-surface p-4 lg:grid-cols-[14rem_minmax(0,1fr)]"
            >
                <div>
                    <h3 className="mb-2 px-2 text-sm font-semibold">Jobs</h3>
                    <ul aria-label="Job logs" className="space-y-1">
                        <li>
                            <button
                                type="button"
                                aria-pressed={job === null}
                                onClick={() => selectJob(null)}
                                className={jobButton}
                            >
                                All output
                            </button>
                        </li>
                        {progress?.jobs.map((entry) => (
                            <li key={entry.id}>
                                <button
                                    type="button"
                                    aria-pressed={job === entry.id}
                                    onClick={() => selectJob(entry.id)}
                                    className={jobButton}
                                >
                                    <span>{entry.name}</span>
                                    <PipelineStatus value={entry.status} />
                                </button>
                            </li>
                        ))}
                    </ul>
                    {!progress?.jobs.length && (
                        <p className="mt-2 px-2 text-xs text-muted">
                            {isActive(run.status) ? 'Jobs appear when they start.' : 'No job steps available.'}
                        </p>
                    )}
                </div>
                <div className="flex min-w-0 flex-col overflow-hidden rounded-lg bg-subtle/60">
                    <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-3 py-2.5">
                        <div className="flex flex-wrap items-center gap-2">
                            <h3 className="text-sm font-semibold">{logLabel}</h3>
                            <span role="status" className="text-xs text-muted">
                                {connection === 'retrying'
                                    ? 'Reconnecting…'
                                    : connection === 'unavailable'
                                      ? 'Updates unavailable'
                                      : isActive(run.status) && connection === 'connected'
                                        ? 'Live'
                                        : null}
                            </span>
                        </div>
                        <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-xs">
                            {archive && (
                                <a
                                    className="font-medium text-brand hover:underline"
                                    href={base + '/-/artifacts/' + archive.id}
                                >
                                    Download log
                                </a>
                            )}
                            <label className="flex cursor-pointer items-center gap-1.5 text-muted">
                                <input
                                    type="checkbox"
                                    checked={follow}
                                    onChange={(event) => setFollow(event.currentTarget.checked)}
                                />
                                Follow output
                            </label>
                        </div>
                    </div>
                    {(output?.clipped || progress?.captureLimitReached) && (
                        <p className="px-3 pb-2 text-xs text-warning-text">
                            {output?.clipped && 'Showing the last 64 KiB of this output. '}
                            {progress?.captureLimitReached && 'The run reached the 8 MiB log capture limit.'}
                        </p>
                    )}
                    <pre
                        ref={logRef}
                        aria-label={logLabel}
                        tabIndex={0}
                        onWheel={(event) => {
                            if (event.deltaY < 0) setFollow(false);
                        }}
                        className="max-h-[32rem] min-h-60 overflow-auto bg-canvas/70 p-3 font-mono text-xs leading-relaxed wrap-anywhere whitespace-pre-wrap lg:max-h-none lg:min-h-[clamp(15rem,60dvh,32rem)] lg:flex-1 lg:[contain:size]"
                    >
                        {output ? output.text || 'No output from this job.' : logPlaceholder}
                    </pre>
                </div>
            </section>
            <section className="rounded-xl bg-surface p-4">
                <h3 className="mb-1 text-sm font-semibold">Artifacts and reports</h3>
                {artifacts.length === 0 ? (
                    <p className="text-sm text-muted">
                        {isActive(run.status)
                            ? 'Outputs will appear when the run finishes.'
                            : 'No outputs were stored for this run.'}
                    </p>
                ) : (
                    <ul>
                        {artifacts.map((artifact) => (
                            <li
                                key={artifact.id}
                                className="flex flex-wrap items-center justify-between gap-2 rounded-md px-2 py-2 text-sm hover:bg-subtle"
                            >
                                <a
                                    className="font-medium text-brand hover:underline"
                                    href={base + '/-/artifacts/' + artifact.id}
                                >
                                    {artifact.filename}
                                </a>
                                <code className="text-xs text-muted" title={artifact.digest}>
                                    sha256:{artifact.digest.slice(0, 14)}
                                </code>
                            </li>
                        ))}
                    </ul>
                )}
            </section>
        </div>
    );
}

const jobButton =
    'flex w-full items-center justify-between gap-2 rounded-lg px-2 py-2 text-left text-sm text-muted hover:bg-subtle aria-pressed:bg-subtle aria-pressed:font-semibold aria-pressed:text-ink';
