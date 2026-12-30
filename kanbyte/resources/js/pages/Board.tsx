import { Head, router } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState } from 'react';

import { ActionToasts } from '../components/board/ActionToasts';
import { BoardColumn } from '../components/board/BoardColumn';
import { EssentialSetupDialog } from '../components/board/EssentialSetupDialog';
import { NewBriefDialog } from '../components/board/NewBriefDialog';
import { TagFilter } from '../components/board/TagFilter';
import { GearIcon, MoonIcon, SunIcon } from '../components/board/icons';
import { BrandMarkNav } from '../components/ui/BrandLogo';
import { Button } from '../components/ui/Button';
import { useEventStream } from '../hooks/useEventStream';
import { useTheme } from '../lib/theme';
import type {
    AgentRegistryEntry,
    BoardColumn as BoardColumnData,
    DependencyEdge,
    EventRow,
    RunSummary,
    TodoResource,
} from '../types/board';

// The Board page (Phase F-1; task 6.1; board-ui R1): six stage columns
// (Brief, Spec, Tasks, Review, Test, Done — overall.drawio order) + the
// agent-generated tag filter.
//
// Live updates (F7; design decision 4): the page subscribes to the SSE event
// stream; every event-log frame can move the board, so a frame schedules a
// DEBOUNCED `router.reload()` — one reload per burst of events. The reload
// keeps the server the source of truth (thin client — decision 9: no
// client-side board assembly to drift from the API), preserves the current
// URL (the `?tag=` filter survives the reload), `preserveState` keeps open
// History dropdowns and forms alive, and `preserveScroll` keeps the board
// position. Targeted state updates were rejected: they would duplicate the
// server-side board assembly in the client.
//
// The tag filter is a query param applied server-side (TagFilter docs) —
// the same exact-tag surface as `GET /api/board?tag=`.

interface Props {
    board: BoardColumnData[];
    tags: string[];
    activeTag: string | null;
    todos: Record<string, TodoResource[]>;
    dependencies: Record<string, DependencyEdge[]>;
    /** F9 stall badge: tickets whose agent run is stalled (derived display
     *  state — additive board-page prop, Phase F-2). */
    stalledTickets: string[];
    /** The agent registry (add-agent-registry; single fetch): every entry —
     *  the card Assign dropdown lists the ENABLED names, the card/todo
     *  avatars resolve each `assigned_agent` icon from the same list (gap G4
     *  closure). */
    agents: AgentRegistryEntry[];
    /** Each ticket's run summaries (add-session-recovery D6; single fetch,
     *  keyed by reference, owning run first) — the launch menu's per-run
     *  lines. */
    runs: Record<string, RunSummary[]>;
    /** The single global OpenCode endpoint — the launch menu's read-only
     *  display (D7: no per-session endpoint choice). */
    opencodeApiUrl: string;
    /** The global default model (the pin chain's last explicit tier) — a
     *  restart model choice. */
    opencodeModel: string | null;
    /** The essential-config state (enforce-config-dependencies): true while
     *  the essential-config subset (`SettingKey::ESSENTIAL` — project_dir
     *  today) is unset. Drives the guidance dialog + the amber header
     *  indicator (display state — the parity doors enforce the rest). */
    essentialConfigIncomplete: boolean;
}

/** Bursts of event frames collapse into one board reload. */
const RELOAD_DEBOUNCE_MS = 250;

export default function Board({
    board,
    tags,
    activeTag,
    todos,
    dependencies,
    stalledTickets,
    agents,
    runs,
    opencodeApiUrl,
    opencodeModel,
    essentialConfigIncomplete,
}: Props) {
    const reloadTimer = useRef<number | null>(null);
    const { theme, toggle } = useTheme();
    const isDark = theme === 'dark';
    // The "!"-reopen signal (enforce-config-dependencies Batch E decision 13):
    // the indicator click increments it; the dialog watches the change, clears
    // the STORED dismissal flag, and reopens. Starts at 0 (no reopen yet).
    const [reopenSignal, setReopenSignal] = useState(0);

    const handleEvent = useCallback((_event: EventRow) => {
        if (reloadTimer.current !== null) {
            window.clearTimeout(reloadTimer.current);
        }
        reloadTimer.current = window.setTimeout(() => {
            reloadTimer.current = null;
            // Inertia v3: reload preserves component state by default
            // (ReloadOptions omits preserveState/preserveScroll) — open
            // History dropdowns and forms survive the live reload.
            router.reload();
        }, RELOAD_DEBOUNCE_MS);
    }, []);

    const { connected } = useEventStream(handleEvent);

    useEffect(
        () => () => {
            if (reloadTimer.current !== null) {
                window.clearTimeout(reloadTimer.current);
            }
        },
        [],
    );

    return (
        <>
            <Head title="Kanbyte Board" />

            <div className="flex min-h-screen flex-col bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
                {/* Header order pinned (reorder-board-header; board-ui): brand
                    → Live → New Brief → tag filter on the left; theme + gear
                    right-aligned (gear furthest right). Pure repositioning —
                    every control keeps its behavior, wiring, labels, and test
                    ids. */}
                <header className="flex flex-wrap items-center gap-4 border-b border-zinc-200 bg-white px-6 py-3 dark:border-zinc-800 dark:bg-zinc-900">
                    {/* Brand-left = the approved FULL wordmark logo (§9/D9): the
                        h1 element stays (heading level + accessible name are
                        load-bearing for the pinned order test); the inline SVG
                        carries the outlined Inter paths + app-theme ink. The
                        mark is ALSO the homepage nav (§10/D10 — on `/` the
                        click is a data refetch; BrandMarkNav owns the rule). */}
                    <h1 className="text-lg font-semibold">
                        <BrandMarkNav />
                    </h1>

                    {/* Live indicator (the SSE connection state) — the dot's
                        colours are semantic tokens (success = connected,
                        warning = reconnecting; D2 — colour carries meaning).
                        The indicator's position + behaviour are pinned
                        (board-ui header order). */}
                    <span
                        className="flex items-center gap-1.5 text-xs text-zinc-500 dark:text-zinc-400"
                        title={connected ? 'Live event stream connected' : 'Event stream reconnecting…'}
                    >
                        <span
                            className={`h-2 w-2 rounded-full ${connected ? 'bg-success' : 'bg-warning'}`}
                            aria-hidden="true"
                        />
                        {connected ? 'Live' : 'Reconnecting…'}
                    </span>

                    {/* The New Brief dialog carries the ticket-creation
                        prerequisite state (Batch G 8.1): while a prerequisite
                        is unset (today: project_dir — the essential set IS
                        the ticket-creation prerequisite set; the prop is
                        data-driven off it), the dialog gates pre-emptively
                        (decision 27's disabled-with-reason shape). */}
                    <NewBriefDialog onCreated={() => router.reload()} prerequisiteUnset={essentialConfigIncomplete} />

                    <TagFilter tags={tags} activeTag={activeTag} />

                    <div className="ml-auto flex items-center gap-3">
                        {/* Theme toggle (add-theme-toggle D4; migrated to the
                            settings store by add-settings-page D3; REVERTED to
                            the icon button per the owner's SECOND ruling in
                            establish-design-system-and-ui-consistency D4b —
                            the icon shows the TARGET, sun → light, moon →
                            dark; aria-pressed IS the dark state — the main
                            board-ui spec's assistive-technology wording; the
                            token system's icon-button treatment via the Button
                            primitive). The toggle writes through PUT
                            /api/settings/theme (optimistic; revert + toast on
                            failure — lib/theme; the write is unchanged, D8). */}
                        <Button
                            variant="ghost"
                            icon={isDark ? <SunIcon /> : <MoonIcon />}
                            onClick={toggle}
                            aria-label={isDark ? 'Switch to light theme' : 'Switch to dark theme'}
                            title={isDark ? 'Switch to light theme' : 'Switch to dark theme'}
                            aria-pressed={isDark}
                        />

                        {/* The essential-config indicator (enforce-config-dependencies —
                            the owner's "a warning in the top menu next to settings, a
                            amber !"): the persistent sign-post while essential config is
                            incomplete — it SURVIVES dismissing the guidance dialog and
                            disappears once project_dir is set. Additive between the theme
                            toggle and the gear (the pinned header order is NOT
                            reordered — the gear stays furthest right). The design-system
                            WARNING token family (the amber the Live indicator uses);
                            click → REOPENS the guidance dialog (Batch E decision 13: the
                            "!" click is the inverse intent of dismissal — "show me now" —
                            so it clears the persisted dismissal and brings the dialog
                            back; the gear → /settings stays for the full-settings route).
                            A real button + accessible name (a11y) + FOCUS_RING (the
                            Button primitive). */}
                        {essentialConfigIncomplete && (
                            <Button
                                variant="ghost"
                                icon={
                                    <span
                                        aria-hidden="true"
                                        className="flex h-4 w-4 items-center justify-center rounded-full border border-warning bg-warning-soft text-[10px] font-bold leading-none text-warning-text"
                                    >
                                        !
                                    </span>
                                }
                                onClick={() => setReopenSignal((signal) => signal + 1)}
                                aria-label="Essential config incomplete — reopen the setup dialog"
                                title="Essential config incomplete — reopen the setup dialog"
                                data-testid="essential-config-indicator"
                            />
                        )}

                        {/* Settings affordance (board-ui add-settings-page): the
                            gear navigates to /settings; keyboard-operable (a real
                            button) and labelled for assistive technology. */}
                        <Button
                            variant="ghost"
                            icon={<GearIcon />}
                            onClick={() => router.visit('/settings')}
                            aria-label="Open settings"
                            title="Settings"
                            data-testid="open-settings"
                        />
                    </div>
                </header>

                <main className="flex flex-1 items-start gap-4 overflow-x-auto p-6">
                    {board.map((column) => (
                        <BoardColumn
                            key={column.stage}
                            column={column}
                            todos={todos}
                            dependencies={dependencies}
                            stalledTickets={stalledTickets}
                            agents={agents}
                            runs={runs}
                            opencodeApiUrl={opencodeApiUrl}
                            opencodeModel={opencodeModel}
                        />
                    ))}
                </main>
            </div>

            {/* The one error surface every board control reports to (F-2). */}
            <ActionToasts />

            {/* The quick-essential-setup guidance (enforce-config-dependencies):
                dismissible, never a gate — renders while essential config is
                incomplete (the component owns the persistent dismissal). The
                "!"-reopen signal (Batch E decision 13) clears the stored
                dismissal + reopens on every indicator click. */}
            <EssentialSetupDialog incomplete={essentialConfigIncomplete} reopenSignal={reopenSignal} />
        </>
    );
}
