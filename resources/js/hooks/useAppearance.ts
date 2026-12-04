import { useCallback, useEffect, useState } from 'react';

export type Appearance = 'light' | 'dark' | 'system';

const STORAGE_KEY = 'devoption-appearance';
const CHANGE_EVENT = 'devoption:appearance';

function readStoredAppearance(): Appearance {
    if (typeof window === 'undefined') {
        return 'system';
    }

    try {
        const value = window.localStorage.getItem(STORAGE_KEY);
        if (value === 'light' || value === 'dark' || value === 'system') {
            return value;
        }
    } catch {
        // Ignore storage errors (e.g. private browsing restrictions).
    }

    return 'system';
}

function applyAppearance(appearance: Appearance) {
    if (typeof window === 'undefined') {
        return;
    }

    const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
    const isDark = appearance === 'dark' || (appearance === 'system' && prefersDark);

    document.documentElement.classList.toggle('dark', isDark);
}

export function useAppearance() {
    const [appearance, setAppearance] = useState<Appearance>('system');

    useEffect(() => {
        const initial = readStoredAppearance();
        setAppearance(initial);
        applyAppearance(initial);

        const media = window.matchMedia('(prefers-color-scheme: dark)');

        const handleMediaChange = () => {
            if (readStoredAppearance() === 'system') {
                applyAppearance('system');
            }
        };

        const handleSync = () => {
            const next = readStoredAppearance();
            setAppearance(next);
            applyAppearance(next);
        };

        media.addEventListener('change', handleMediaChange);
        window.addEventListener('storage', handleSync);
        window.addEventListener(CHANGE_EVENT, handleSync);

        return () => {
            media.removeEventListener('change', handleMediaChange);
            window.removeEventListener('storage', handleSync);
            window.removeEventListener(CHANGE_EVENT, handleSync);
        };
    }, []);

    const updateAppearance = useCallback((next: Appearance) => {
        setAppearance(next);
        applyAppearance(next);

        try {
            window.localStorage.setItem(STORAGE_KEY, next);
        } catch {
            // Ignore storage errors.
        }

        window.dispatchEvent(new Event(CHANGE_EVENT));
    }, []);

    return { appearance, updateAppearance } as const;
}
