import { usePage } from '@inertiajs/react';
import { ImpersonationBanner } from '../components/ImpersonationBanner';
import type { SharedProps } from '../types';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    const { auth } = usePage<SharedProps>().props;
    return (
        <div className="flex min-h-screen flex-col bg-canvas text-ink">
            {auth?.impersonating && auth.user && <ImpersonationBanner name={auth.user.name} />}
            <main className="flex flex-1 items-center justify-center gap-4 px-6 text-muted">
                <span className="border-r border-line-strong pr-4 text-lg font-medium text-brand">{error.status}</span>
                <p className="text-sm">{error.message}</p>
            </main>
        </div>
    );
}
