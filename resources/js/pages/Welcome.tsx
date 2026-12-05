import { Link, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import laravel from '../../images/laravel.svg';
import sky from '../../images/sky.webp';
import { DevOptionLogo } from '../components/DevOptionLogo';
import { ThemeToggle } from '../components/ThemeToggle';
import type { SharedProps } from '../types';

interface Props {
    laravelVersion: string;
    registrationEnabled: boolean;
}

const docs = 'https://laravel.com/rust/docs';

export default function Welcome({ laravelVersion, registrationEnabled }: Props) {
    const { auth } = usePage<SharedProps>().props;

    return (
        <div className="relative flex min-h-screen flex-col items-center justify-center overflow-hidden bg-canvas text-muted">
            <Terrain />

            <header className="absolute inset-x-0 top-0 z-10 flex h-18 items-center justify-between px-8">
                <Link href="/" className="inline-flex items-center text-ink">
                    <DevOptionLogo className="h-7 w-auto" />
                </Link>

                <nav className="flex items-center gap-3">
                    <ThemeToggle />
                    {auth.user ? (
                        <Link
                            href="/dashboard"
                            className="rounded-lg bg-brand px-4 py-1.5 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                        >
                            Dashboard
                        </Link>
                    ) : (
                        <>
                            <Link
                                href="/login"
                                className="rounded-lg bg-surface/80 px-4 py-1.5 text-sm font-medium text-ink backdrop-blur-xs transition hover:bg-surface hover:text-brand"
                            >
                                Log in
                            </Link>
                            {registrationEnabled && (
                                <Link
                                    href="/register"
                                    className="rounded-lg bg-brand px-4 py-1.5 text-sm font-medium text-brand-foreground transition hover:bg-brand-hover"
                                >
                                    Register
                                </Link>
                            )}
                        </>
                    )}
                </nav>
            </header>

            <footer className="absolute inset-x-0 bottom-6 flex items-center justify-center gap-4">
                <img
                    src={laravel}
                    alt="Laravel"
                    title={`Laravel for Rust v${laravelVersion}`}
                    className="h-6 w-auto opacity-65 dark:invert"
                />
                <a
                    href={docs}
                    target="_blank"
                    rel="noreferrer"
                    className="text-[11px] font-medium text-muted underline decoration-line-strong underline-offset-4 transition hover:text-brand hover:decoration-brand"
                >
                    Documentation
                </a>
            </footer>
        </div>
    );
}

/** Draws the WebGPU terrain, keeping the sky image for browsers without WebGPU. */
function Terrain() {
    const canvas = useRef<HTMLCanvasElement>(null);
    const [rendering, setRendering] = useState(false);

    useEffect(() => {
        let stop: (() => void) | undefined;
        let cancelled = false;

        import('../welcome/terrain')
            .then(({ renderTerrain }) => {
                if (cancelled || !canvas.current) return;
                return renderTerrain(canvas.current);
            })
            .then((dispose) => {
                if (!dispose) return;
                if (cancelled) return dispose();
                stop = dispose;
                setRendering(true);
            })
            .catch(() => undefined);

        return () => {
            cancelled = true;
            stop?.();
        };
    }, []);

    return (
        <>
            {!rendering && (
                <div
                    className="absolute inset-0 bg-cover bg-top bg-no-repeat opacity-20 dark:opacity-10"
                    style={{ backgroundImage: `url(${sky})` }}
                />
            )}
            <canvas ref={canvas} aria-hidden className="pointer-events-none absolute inset-0 size-full" />
        </>
    );
}
