import { useCallback, useState } from 'react';

// Theme (add-theme-toggle): class-based light/dark — the `.dark` class on
// <html> flips every `dark:` utility (app.css @custom-variant, D1). Pure
// client state (D5): no endpoint, no event — the choice lives in localStorage.
//
// Resolution (D2): an explicit toggle STICKS (applyTheme persists, overriding
// the OS preference thereafter); with no stored choice the board follows
// `prefers-color-scheme`. The initial application is NOT in this module: the
// blocking inline script in resources/views/app.html mirrors
// resolveInitialTheme() and does NOT persist — an OS-derived value must not
// pin the theme (board-ui: "default to the OS prefers-color-scheme when no
// choice has been made").
//
// FOUC (D3): that head script sets `.dark` before the body paints (and the
// empty <body> carries the matching bg utilities, so the pre-mount canvas
// paints themed too). useTheme hydrates from the applied class: the DOM +
// localStorage are the single source of truth. (An Inertia <Head> script
// would be committed from useEffect AFTER the first paint — too late.)

export type Theme = 'light' | 'dark';

const STORAGE_KEY = 'kanbyte-theme';

/** The stored choice → the OS preference → light (D2). Mirrored EXACTLY by
 *  the blocking head script in resources/views/app.html — keep both in sync. */
export function resolveInitialTheme(): Theme {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored === 'light' || stored === 'dark') {
        return stored;
    }
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

/** Applies `theme` to <html> AND stores it — the explicit-toggle path (D2). */
export function applyTheme(theme: Theme): void {
    document.documentElement.classList.toggle('dark', theme === 'dark');
    localStorage.setItem(STORAGE_KEY, theme);
}

export interface ThemeState {
    theme: Theme;
    toggle: () => void;
}

/** The board's theme state, hydrated from the already-applied class (D3). */
export function useTheme(): ThemeState {
    const [theme, setTheme] = useState<Theme>(() =>
        document.documentElement.classList.contains('dark') ? 'dark' : 'light',
    );

    const toggle = useCallback(() => {
        const next: Theme = theme === 'dark' ? 'light' : 'dark';
        applyTheme(next);
        setTheme(next);
    }, [theme]);

    return { theme, toggle };
}
