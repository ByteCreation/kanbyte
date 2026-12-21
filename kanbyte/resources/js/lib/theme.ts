import { useCallback, useState } from 'react';

import { performAction } from './boardActions';

// Theme (add-theme-toggle D3; migrated to the settings store by
// add-settings-page D3): class-based light/dark — the `.dark` class on
// <html> flips every `dark:` utility (app.css @custom-variant, D1).
//
// The choice lives in the SERVER-SIDE SETTINGS STORE, not client storage:
// the toggle writes through `PUT /api/settings/theme` (optimistic DOM flip,
// then the request; on failure, revert + surface the error — board-ui
// add-settings-page). The initial application is NOT in this module: the
// blocking inline script in resources/views/app.html renders the
// server-side value (db override → prefers-color-scheme → light) before
// first paint — FOUC-safe (D3). `localStorage['kanbyte-theme']` is no
// longer read or written: a previously stored choice falls back to the OS
// preference until re-toggled (single-user dev tool — documented, not
// migrated).
//
// useTheme hydrates from the applied class: the DOM is the single source of
// truth. (An Inertia <Head> script would be committed from useEffect AFTER
// the first paint — too late.)

export type Theme = 'light' | 'dark';

/** Applies `theme` to <html> — the DOM flip ONLY, no persistence (the store
 *  is the persistence; this is the optimistic half of the toggle). */
export function applyTheme(theme: Theme): void {
    document.documentElement.classList.toggle('dark', theme === 'dark');
}

export interface ThemeState {
    theme: Theme;
    toggle: () => void;
}

/** The theme state, hydrated from the already-applied class (the head script
 *  set it pre-paint). The toggle is OPTIMISTIC: flip the DOM + state, then
 *  write the setting; on failure, revert to the last known theme and surface
 *  the error through the shared action-toast channel (boardActions). */
export function useTheme(): ThemeState {
    const [theme, setTheme] = useState<Theme>(() =>
        document.documentElement.classList.contains('dark') ? 'dark' : 'light',
    );

    const toggle = useCallback(() => {
        const previous = theme;
        const next: Theme = previous === 'dark' ? 'light' : 'dark';
        applyTheme(next);
        setTheme(next);

        void performAction(
            '/api/settings/theme',
            { method: 'PUT', body: JSON.stringify({ value: next }) },
            'The theme could not be saved ({status}).',
        ).then((saved) => {
            if (!saved) {
                // The failed-write revert (board-ui add-settings-page): the
                // toggle goes back to the last known theme; performAction
                // already reported the API's message.
                applyTheme(previous);
                setTheme(previous);
            }
        });
    }, [theme]);

    return { theme, toggle };
}
