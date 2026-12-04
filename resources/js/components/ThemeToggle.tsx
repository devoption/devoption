import { type Appearance, useAppearance } from '../hooks/useAppearance';

const OPTIONS: Array<{ value: Appearance; label: string }> = [
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
    { value: 'system', label: 'System' },
];

export function ThemeToggle() {
    const { appearance, updateAppearance } = useAppearance();

    return (
        <div role="group" aria-label="Appearance" className="inline-flex items-center rounded-lg bg-ink/6 p-0.5">
            {OPTIONS.map(({ value, label }) => {
                const active = appearance === value;

                return (
                    <button
                        key={value}
                        type="button"
                        onClick={() => updateAppearance(value)}
                        aria-pressed={active}
                        title={label}
                        className={`inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-xs font-medium transition ${
                            active ? 'bg-surface text-brand' : 'text-muted hover:text-ink'
                        }`}
                    >
                        <ModeIcon mode={value} />
                        <span className="sr-only">{label}</span>
                    </button>
                );
            })}
        </div>
    );
}

function ModeIcon({ mode }: { mode: Appearance }) {
    if (mode === 'light') {
        return (
            <svg
                className="size-3.5"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.75"
                strokeLinecap="round"
                strokeLinejoin="round"
                aria-hidden="true"
            >
                <circle cx="12" cy="12" r="4" />
                <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" />
            </svg>
        );
    }

    if (mode === 'dark') {
        return (
            <svg
                className="size-3.5"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.75"
                strokeLinecap="round"
                strokeLinejoin="round"
                aria-hidden="true"
            >
                <path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" />
            </svg>
        );
    }

    return (
        <svg
            className="size-3.5"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.75"
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
        >
            <rect width="20" height="14" x="2" y="3" rx="2" />
            <path d="M8 21h8M12 17v4" />
        </svg>
    );
}
