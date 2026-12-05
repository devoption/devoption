import { Link } from '@inertiajs/react';

type Section = 'Files' | 'Commits' | 'Branches' | 'Merge Requests' | 'Tags' | 'Releases' | 'Pipelines' | 'Registry';

export function RepositoryNav({ base, current, branch }: { base: string; current: Section; branch?: string }) {
    const links: { label: Section; href: string }[] = [
        { label: 'Files', href: current === 'Commits' && branch ? `${base}/-/tree/${branch}` : base },
        { label: 'Commits', href: `${base}/-/commits${branch ? `/${branch}` : ''}` },
        { label: 'Branches', href: `${base}/-/branches` },
        { label: 'Merge Requests', href: `${base}/-/merge-requests` },
        { label: 'Tags', href: `${base}/-/tags` },
        { label: 'Releases', href: `${base}/-/releases` },
        { label: 'Pipelines', href: `${base}/-/pipelines` },
        { label: 'Registry', href: `${base}/-/artifacts` },
    ];

    return (
        <nav
            aria-label="Repository"
            className="inline-flex max-w-full flex-wrap items-center gap-1 rounded-xl bg-subtle/70 p-1"
        >
            {links.map(({ label, href }) => (
                <Link
                    key={label}
                    href={href}
                    aria-current={current === label ? 'page' : undefined}
                    className={`rounded-lg px-3 py-1.5 text-xs font-medium transition focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand ${
                        current === label ? 'bg-surface text-ink' : 'text-muted hover:text-ink'
                    }`}
                >
                    {label}
                </Link>
            ))}
        </nav>
    );
}
