import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

void createInertiaApp({
    serverHead: true,
    progress: {
        // The progress bar rides the PRIMARY token (remediate-design-consistency-
        // audit finding 1 — H1: no hardcoded hex). Inertia inlines the colour
        // verbatim into its injected progress CSS (`background: ${color}`), so a
        // CSS variable passes through and resolves AT RENDER TIME — the token's
        // per-theme value in BOTH themes (light blue-600 / dark blue-500),
        // flipping with the `.dark` class without any re-read (a one-shot
        // getComputedStyle read would go stale on a theme toggle).
        color: 'var(--kb-primary)',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
