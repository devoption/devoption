import { Link } from '@inertiajs/react';
import Markdown from 'react-markdown';

const markdownClass =
    'min-w-0 space-y-4 text-sm leading-7 wrap-anywhere text-ink [&_a]:font-medium [&_a]:text-brand [&_a]:underline [&_blockquote]:pl-4 [&_blockquote]:text-muted [&_code]:rounded [&_code]:bg-subtle [&_code]:px-1 [&_h1]:text-xl [&_h2]:text-lg [&_h3]:text-base [&_h1]:font-semibold [&_h2]:font-semibold [&_h3]:font-semibold [&_ol]:list-decimal [&_ul]:list-disc [&_ol]:pl-6 [&_ul]:pl-6 [&_pre]:overflow-x-auto [&_pre]:rounded-lg [&_pre]:bg-subtle [&_pre]:p-3 [&_pre_code]:bg-transparent [&_pre_code]:px-0';

export function RepositoryMarkdown({
    text,
    resolveLink,
}: {
    text: string;
    resolveLink?: (href: string) => string | undefined;
}) {
    return (
        <div className={markdownClass}>
            <Markdown
                skipHtml
                disallowedElements={['img']}
                components={{
                    a: ({ children, href = '' }) => {
                        const internal = resolveLink?.(href);
                        if (internal) return <Link href={internal}>{children}</Link>;
                        if (/^https?:\/\//i.test(href))
                            return (
                                <a href={href} rel="noreferrer" target="_blank">
                                    {children}
                                </a>
                            );
                        return <span>{children}</span>;
                    },
                }}
            >
                {text}
            </Markdown>
        </div>
    );
}
