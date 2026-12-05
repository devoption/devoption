export interface MergeRequestSummary {
    id: number;
    title: string;
    sourceBranch: string;
    targetBranch: string;
    status: string;
    createdAt: string;
}

export function BranchPair({ source, target }: { source: string; target: string }) {
    return (
        <span className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted">
            <code className="wrap-anywhere text-ink">{source}</code>
            <span aria-label="into" role="img">
                →
            </span>
            <code className="wrap-anywhere text-ink">{target}</code>
        </span>
    );
}

export const newRequestButton =
    'inline-flex rounded-lg bg-brand px-4 py-2 text-sm font-semibold text-brand-foreground transition hover:bg-brand-hover disabled:opacity-60';
