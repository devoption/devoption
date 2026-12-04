interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <div className="flex min-h-screen items-center justify-center bg-canvas px-6 text-ink">
            <main className="flex items-center gap-4 text-muted">
                <span className="border-r border-line-strong pr-4 text-lg font-medium text-brand">{error.status}</span>
                <p className="text-sm">{error.message}</p>
            </main>
        </div>
    );
}
