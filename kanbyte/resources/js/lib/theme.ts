import { useCallback, useState } from 'react';

import { performActionDetailed, type ActionResult } from './boardActions';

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
    /** Set the theme to an explicit value (the Appearance pane's SELECT —
     *  save-behaviour unification §9.2): the SAME optimistic mechanism as the
     *  toggle (DOM flip + state, then the PUT; revert + surfaced error on
     *  failure), so the select and the board/header toggle share ONE path and
     *  the theme applies WITHOUT a Save click or a manual refresh. Returns the
     *  write's outcome (the detailed action result) so a caller can report it
     *  per-field — the settings row's green/red indicator (§9.3). A no-op when
     *  `next` already IS the current theme (no request fires). */
    set: (next: Theme) => Promise<ActionResult>;
}

/** The theme state, hydrated from the already-applied class (the head script
 *  set it pre-paint). The toggle is OPTIMISTIC: flip the DOM + state, then
 *  write the setting; on failure, revert to the last known theme and surface
 *  the error through the shared action-toast channel (boardActions). */
export function useTheme(): ThemeState {
    const [theme, setTheme] = useState<Theme>(() =>
        document.documentElement.classList.contains('dark') ? 'dark' : 'light',
    );

    /** The shared optimistic write (D2 — the select and the toggle are ONE
     *  mechanism): flip the DOM + state, PUT the setting, revert on failure.
     *  Returns the outcome so the caller can report it per-field. */
    const persist = useCallback((previous: Theme, next: Theme): Promise<ActionResult> => {
        applyTheme(next);
        setTheme(next);
        return performActionDetailed(
            '/api/settings/theme',
            { method: 'PUT', body: JSON.stringify({ value: next }) },
            'The theme could not be saved ({status}).',
        ).then((result) => {
            if (!result.ok) {
                // The failed-write revert (board-ui add-settings-page):
                // back to the last known theme; performActionDetailed
                // already reported the API's message to the shared channel.
                applyTheme(previous);
                setTheme(previous);
            }
            return result;
        });
    }, []);

    const toggle = useCallback(() => {
        const previous = theme;
        const next: Theme = previous === 'dark' ? 'light' : 'dark';
        void persist(previous, next);
    }, [theme, persist]);

    const set = useCallback(
        (next: Theme): Promise<ActionResult> => {
            if (next === theme) {
                return Promise.resolve({ ok: true, message: null });
            }
            return persist(theme, next);
        },
        [theme, persist],
    );

    return { theme, toggle, set };
}
