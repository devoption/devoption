export function UnifiedDiff({ patch }: { patch: string }) {
    let inHunk = false;
    const lines = patch
        .replace(/\n$/, '')
        .split('\n')
        .map((line) => {
            if (line.startsWith('diff --git ')) {
                inHunk = false;
                return { line, tone: 'bg-subtle py-2 font-semibold text-ink' };
            }
            if (line.startsWith('@@ ')) {
                inHunk = true;
                return { line, tone: 'bg-brand-subtle text-brand' };
            }
            if (inHunk && line.startsWith('+')) return { line, tone: 'bg-success-bg text-success-text' };
            if (inHunk && line.startsWith('-')) return { line, tone: 'bg-danger/10 text-danger' };
            return { line, tone: inHunk ? 'text-ink' : 'text-muted' };
        });

    return (
        <pre
            aria-label="Unified diff"
            tabIndex={0}
            className="overflow-x-auto bg-canvas/70 font-mono text-xs leading-relaxed"
        >
            <code className="block min-w-max">
                {lines.map(({ line, tone }, index) => (
                    <span className={'block min-h-[1lh] px-5 ' + tone} key={index}>
                        {line}
                    </span>
                ))}
            </code>
        </pre>
    );
}
