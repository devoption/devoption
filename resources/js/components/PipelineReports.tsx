import { type ReactNode, useEffect, useId, useState } from 'react';

type Report<T> = { state: 'missing' } | { state: 'unavailable' } | { state: 'ready'; data: T };
type Severity = 'critical' | 'high' | 'medium' | 'low' | 'unknown';
type Counts = { passed: number; failed: number; skipped: number };
type Metric = { count: number; covered: number };
type Metrics = { lines: Metric; functions: Metric; regions: Metric };
type Finding = {
    id: string;
    package: string;
    installed: string;
    fixed: string | null;
    severity: Severity;
    title: string | null;
    target: string;
};
interface Reports {
    dependencies: Report<{ total: number; components: { name: string; version: string | null; ecosystem: string }[] }>;
    vulnerabilities: Report<{ targets: number; total: number; findings: Finding[] } & Record<Severity, number>>;
    coverage: Report<{ totals: Metrics; totalFiles: number; files: { path: string; metrics: Metrics }[] }>;
    tests: Report<{
        counts: Counts;
        suites: { name: string; counts: Counts }[];
        totalSuites: number;
        failures: { suite: string; name: string }[];
    }>;
    doctests: Report<Counts>;
}

type Tab = 'dependencies' | 'vulnerabilities' | 'coverage' | 'tests';
type Row = readonly ReactNode[];
const severities: Severity[] = ['critical', 'high', 'medium', 'low', 'unknown'];

function available<T>(report: Report<T>): T | undefined {
    return report.state === 'ready' ? report.data : undefined;
}

function status(report: Report<unknown>) {
    return report.state === 'missing' ? 'Not captured' : 'Preview unavailable';
}

function percentage(metric: Metric): string {
    return metric.count ? ((100 * metric.covered) / metric.count).toFixed(1) + '%' : '—';
}

function tally(counts: Counts) {
    return counts.passed + ' passed · ' + counts.failed + ' failed · ' + counts.skipped + ' skipped';
}

export function PipelineReports({ url }: { url: string }) {
    const [result, setResult] = useState<Reports | 'error' | null>(null);
    const [selected, setSelected] = useState<Tab | null>(null);
    const panelId = useId();

    useEffect(() => {
        const controller = new AbortController();
        void fetch(url, { headers: { Accept: 'application/json' }, cache: 'no-store', signal: controller.signal })
            .then(async (response) => {
                if (!response.ok || !response.headers.get('content-type')?.includes('application/json')) {
                    throw new Error('Pipeline reports unavailable');
                }
                return (await response.json()) as Reports;
            })
            .then((reports) => {
                if (!controller.signal.aborted) setResult(reports);
            })
            .catch(() => {
                if (!controller.signal.aborted) setResult('error');
            });
        return () => controller.abort();
    }, [url]);

    if (result === null)
        return (
            <p role="status" className="text-sm text-muted">
                Loading report summaries…
            </p>
        );
    if (result === 'error')
        return (
            <p role="status" className="text-sm text-muted">
                Report summaries are unavailable. The original files are still available below.
            </p>
        );

    const deps = available(result.dependencies);
    const scans = available(result.vulnerabilities);
    const coverage = available(result.coverage);
    const tests = available(result.tests);
    const doc = available(result.doctests);
    const combined = {
        passed: (tests?.counts.passed ?? 0) + (doc?.passed ?? 0),
        failed: (tests?.counts.failed ?? 0) + (doc?.failed ?? 0),
    };
    const tiles: { id: Tab; label: string; value: ReactNode; caption: ReactNode; warn?: boolean }[] = [
        {
            id: 'dependencies',
            label: 'Dependencies',
            value: deps?.total ?? '—',
            caption: deps ? 'SBOM components' : status(result.dependencies),
        },
        {
            id: 'vulnerabilities',
            label: 'Vulnerabilities',
            value: scans?.total ?? '—',
            caption: scans
                ? scans.targets
                    ? `${scans.critical} critical · ${scans.high} high`
                    : 'No targets reported'
                : status(result.vulnerabilities),
            warn: Boolean(scans?.total),
        },
        {
            id: 'coverage',
            label: 'Rust line coverage',
            value: coverage ? percentage(coverage.totals.lines) : '—',
            caption: coverage
                ? `${coverage.totals.lines.covered} of ${coverage.totals.lines.count} lines`
                : status(result.coverage),
        },
        {
            id: 'tests',
            label: 'Rust tests',
            value: tests || doc ? (combined.failed ? `${combined.failed} failed` : `${combined.passed} passed`) : '—',
            caption:
                tests && doc
                    ? 'Nextest and doctests'
                    : tests
                      ? 'Nextest only'
                      : doc
                        ? 'Doctests only'
                        : result.tests.state === 'unavailable' || result.doctests.state === 'unavailable'
                          ? 'Preview unavailable'
                          : 'Not captured',
            warn: combined.failed > 0,
        },
    ];

    return (
        <div className="space-y-3">
            <div className="grid grid-cols-2 gap-2 lg:grid-cols-4">
                {tiles.map((tile) => (
                    <button
                        key={tile.id}
                        type="button"
                        aria-expanded={selected === tile.id}
                        aria-controls={panelId}
                        onClick={() => setSelected(selected === tile.id ? null : tile.id)}
                        className="flex min-w-0 flex-col items-start rounded-lg bg-canvas/70 px-3 py-2.5 text-left transition hover:bg-subtle focus-visible:outline-2 focus-visible:outline-brand aria-expanded:bg-brand-subtle"
                    >
                        <span className="text-xs font-medium text-muted">{tile.label}</span>
                        <span
                            className={
                                'mt-1 text-lg font-semibold tabular-nums ' +
                                (tile.warn ? 'text-warning-text' : 'text-ink')
                            }
                        >
                            {tile.value}
                        </span>
                        <span className="mt-0.5 text-xs text-muted">{tile.caption}</span>
                    </button>
                ))}
            </div>
            <div id={panelId}>{selected && <ReportDetails key={selected} reports={result} section={selected} />}</div>
        </div>
    );
}

function ReportDetails({ reports, section }: { reports: Reports; section: Tab }) {
    if (section === 'dependencies') {
        const data = available(reports.dependencies);
        return data ? (
            <ReportTable
                label="Dependencies"
                columns={['Package', 'Version', 'Ecosystem']}
                rows={data.components.map((item) => [item.name, item.version ?? '—', item.ecosystem])}
                total={data.total}
            />
        ) : (
            <Empty report={reports.dependencies} />
        );
    }
    if (section === 'vulnerabilities') {
        return <Vulnerabilities report={reports.vulnerabilities} />;
    }
    if (section === 'coverage') {
        const data = available(reports.coverage);
        return data ? (
            <div className="space-y-3">
                <p className="text-xs text-muted">
                    Functions {percentage(data.totals.functions)} · Regions {percentage(data.totals.regions)}
                </p>
                <ReportTable
                    label="Coverage by file"
                    columns={['Source file', 'Line coverage', 'Lines covered']}
                    rows={data.files.map((file) => [
                        file.path,
                        percentage(file.metrics.lines),
                        `${file.metrics.lines.covered} / ${file.metrics.lines.count}`,
                    ])}
                    total={data.totalFiles}
                />
            </div>
        ) : (
            <Empty report={reports.coverage} />
        );
    }
    const tests = available(reports.tests);
    const doc = available(reports.doctests);
    return (
        <div className="space-y-3">
            <p className="text-sm text-muted">
                <strong className="text-ink">Doctests</strong> · {doc ? tally(doc) : status(reports.doctests)}
            </p>
            {tests ? (
                <>
                    {tests.failures.length > 0 && (
                        <ReportTable
                            label="Failed tests"
                            columns={['Test', 'Suite']}
                            rows={tests.failures.map(({ name, suite }) => [name, suite])}
                            total={tests.counts.failed}
                        />
                    )}
                    <ReportTable
                        label="Nextest suites"
                        columns={['Suite', 'Passed', 'Failed', 'Skipped']}
                        rows={tests.suites.map(({ name, counts }) => [
                            name,
                            counts.passed,
                            counts.failed,
                            counts.skipped,
                        ])}
                        total={tests.totalSuites}
                    />
                </>
            ) : (
                <p className="text-sm text-muted">
                    <strong className="text-ink">Nextest</strong> · {status(reports.tests)}
                </p>
            )}
        </div>
    );
}

function Vulnerabilities({ report }: { report: Reports['vulnerabilities'] }) {
    const data = available(report);
    if (!data) return <Empty report={report} />;
    if (!data.total)
        return (
            <p className="text-sm text-muted">
                {data.targets
                    ? `No findings reported across ${data.targets} scan ${data.targets === 1 ? 'target' : 'targets'}.`
                    : 'The report did not list any scan targets.'}
            </p>
        );
    return (
        <div className="space-y-3">
            <div className="flex flex-wrap gap-2 text-xs">
                {severities.map((severity) => (
                    <span key={severity} className="rounded-md bg-subtle px-2 py-1 capitalize text-muted">
                        {severity} {data[severity]}
                    </span>
                ))}
            </div>
            <ReportTable
                label="Vulnerability findings"
                columns={['Finding', 'Severity', 'Dependency', 'Installed', 'Fixed version', 'Scan target']}
                rows={data.findings.map((finding) => [
                    <span key={finding.id} className="block min-w-40">
                        <strong>{finding.id}</strong>
                        {finding.title && <span className="mt-0.5 block text-muted">{finding.title}</span>}
                    </span>,
                    <span
                        key={finding.severity}
                        className={
                            'capitalize ' +
                            (['critical', 'high'].includes(finding.severity) ? 'text-danger' : 'text-muted')
                        }
                    >
                        {finding.severity}
                    </span>,
                    finding.package,
                    finding.installed,
                    finding.fixed ?? 'Not reported',
                    finding.target,
                ])}
                search={data.findings.map((finding) => Object.values(finding).join(' '))}
                total={data.total}
            />
        </div>
    );
}

function Empty({ report }: { report: Report<unknown> }) {
    return <p className="text-sm text-muted">{status(report)}.</p>;
}

function ReportTable({
    label,
    columns,
    rows,
    total,
    search,
}: {
    label: string;
    columns: string[];
    rows: Row[];
    total: number;
    search?: string[];
}) {
    const [query, setQuery] = useState('');
    const [limit, setLimit] = useState(15);
    const normalized = query.trim().toLowerCase();
    const filtered = normalized
        ? rows.filter((row, index) =>
              (search?.[index] ?? row.filter((cell) => typeof cell === 'string' || typeof cell === 'number').join(' '))
                  .toLowerCase()
                  .includes(normalized),
          )
        : rows;
    return (
        <section aria-label={label} className="space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <h4 className="text-sm font-semibold">{label}</h4>
                {rows.length > 0 && (
                    <input
                        type="search"
                        value={query}
                        onChange={(event) => {
                            setQuery(event.target.value);
                            setLimit(15);
                        }}
                        placeholder="Filter rows"
                        aria-label={'Filter ' + label.toLowerCase()}
                        className="max-w-full rounded-lg bg-input px-3 py-1.5 text-sm focus-visible:outline-2 focus-visible:outline-brand"
                    />
                )}
            </div>
            {total > rows.length && (
                <p className="text-xs text-muted">
                    Showing a preview of {rows.length} of {total} rows. Download the report for the full list.
                </p>
            )}
            {filtered.length > 0 ? (
                <div className="overflow-x-auto rounded-lg bg-canvas/60">
                    <table className="w-full text-left text-xs">
                        <thead className="bg-subtle/70 text-muted">
                            <tr>
                                {columns.map((column) => (
                                    <th key={column} scope="col" className="px-3 py-2 font-medium whitespace-nowrap">
                                        {column}
                                    </th>
                                ))}
                            </tr>
                        </thead>
                        <tbody>
                            {filtered.slice(0, limit).map((row, index) => (
                                <tr key={index} className="align-top odd:bg-surface/40">
                                    {row.map((cell, position) => (
                                        <td className="px-3 py-2 wrap-anywhere" key={columns[position]}>
                                            {cell}
                                        </td>
                                    ))}
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            ) : (
                <p className="text-sm text-muted">{normalized ? 'No matching rows.' : 'No entries recorded.'}</p>
            )}
            {filtered.length > limit && (
                <button
                    type="button"
                    onClick={() => setLimit(limit + 15)}
                    className="text-xs font-medium text-brand hover:underline"
                >
                    Show more ({limit} of {filtered.length})
                </button>
            )}
        </section>
    );
}
