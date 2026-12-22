import { router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { performAction } from '../../lib/boardActions';
import type { AgentRegistryEntry, RunSummary } from '../../types/board';
import { RocketIcon } from './icons';

// The launch menu (add-session-recovery D6/D7; board-ui): the rocket control
// on every actionable card's footer control row (Done cards render none —
// R7), opening the ticket's session-management menu.
//
// The menu lists the ticket's runs (owning run first — the board payload's
// `runs` prop, single fetch) with status, session name, tab presence, and the
// session-on-record signal, and offers per-run RECONNECT (restore the herdr
// tab binding of the run's still-available OpenCode session — no new session,
// no prompt) and START NEW SESSION (restart: a fresh session re-paired as a
// new run record carrying the ticket history) + a model choice for restart.
//
// Availability is checked SERVER-SIDE at action time (D6): the reconnect
// endpoint probes the session; a 409 refusal toasts through the shared
// channel and the menu offers Start-new-session for that run (the hint below
// the refused run's row — the button itself is always offered).
//
// The endpoint display is the single global OpenCode URL, READ-ONLY (D7 —
// per-session endpoint choice is multi-node routing, a different
// architecture; kanbyte talks to one OpenCode server). Model choice IS in
// scope: the pin chain's sources (the registry's pins + the global default).
//
// Thin client (decision 9): every action posts through the parity endpoint
// and RELOADS — the server stays the source of truth (the new run's summary
// renders after the reload); errors toast through the shared channel and the
// menu stays open so the user can correct and retry. Keyboard-operable: real
// buttons + labels, Escape/outside-click close (the HistoryDropdown pattern).

interface Props {
    reference: string;
    /** The ticket's run summaries (owning run first) — the board page's
     * `runs` prop (single fetch, keyed by reference). */
    runs: RunSummary[];
    /** The agent registry (the board page's `agents` prop): the restart
     * model choice's pin source (the registry's pins). */
    agents: AgentRegistryEntry[];
    /** The single global OpenCode endpoint — read-only display (D7). */
    opencodeApiUrl: string;
    /** The global default model (`OPENCODE_MODEL`), or null when unset — the
     * pin chain's last explicit tier, offered as a restart choice. */
    opencodeModel: string | null;
}

/** The restart model choices: the pin chain's default (no explicit model —
 * the endpoint resolves assigned agent → default assigned → global → server
 * default), then the registry's distinct pins, then the global default when
 * it is not already a registry pin. */
function modelChoices(
    agents: AgentRegistryEntry[],
    globalDefault: string | null,
): { value: string; label: string; title: string }[] {
    const pins = new Map<string, string[]>();
    for (const entry of agents) {
        if (entry.model === null) {
            continue;
        }
        const names = pins.get(entry.model) ?? [];
        names.push(entry.name);
        pins.set(entry.model, names);
    }
    const choices = [
        {
            value: '',
            label: 'Pin chain (assigned agent → default → server default)',
            title: 'Let the endpoint resolve the model through the pin chain',
        },
    ];
    for (const [model, names] of pins) {
        choices.push({ value: model, label: model, title: `Registry pin — pinned by: ${names.join(', ')}` });
    }
    if (globalDefault !== null && !pins.has(globalDefault)) {
        choices.push({
            value: globalDefault,
            label: `${globalDefault} (global default)`,
            title: 'The global default model (OPENCODE_MODEL)',
        });
    }
    return choices;
}

export function LaunchControl({ reference, runs, agents, opencodeApiUrl, opencodeModel }: Props) {
    const [open, setOpen] = useState(false);
    const [pending, setPending] = useState(false);
    const [model, setModel] = useState('');
    // Runs whose reconnect was REFUSED (the session is unavailable — D6's
    // 409): the row shows the Start-new-session offer (the button itself is
    // always offered; the hint makes the offer explicit).
    const [refused, setRefused] = useState<number[]>([]);
    const container = useRef<HTMLDivElement>(null);

    // Close on outside click or Escape (the HistoryDropdown pattern — the
    // menu stays keyboard-operable).
    useEffect(() => {
        if (!open) {
            return;
        }
        const onPointerDown = (event: MouseEvent) => {
            if (!container.current?.contains(event.target as Node)) {
                setOpen(false);
            }
        };
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                setOpen(false);
            }
        };
        document.addEventListener('mousedown', onPointerDown);
        document.addEventListener('keydown', onKeyDown);
        return () => {
            document.removeEventListener('mousedown', onPointerDown);
            document.removeEventListener('keydown', onKeyDown);
        };
    }, [open]);

    const reconnect = async (run: RunSummary) => {
        if (pending) {
            return;
        }
        setPending(true);
        const ok = await performAction(
            `/api/tickets/${encodeURIComponent(reference)}/reconnect-session`,
            { method: 'POST', body: JSON.stringify({ run_id: run.db_id }) },
            `Could not reconnect ${reference} ({status}).`,
        );
        setPending(false);
        if (ok) {
            setOpen(false);
            // The server stays the source of truth: the reload re-renders the
            // menu from the run summaries (the reattached tab shows).
            router.reload();
        } else {
            // Refused (409 unavailable/sessionless, 404, 422): the toast
            // carried the API's reason; the row offers the restart (D6).
            setRefused((previous) => (previous.includes(run.db_id) ? previous : [...previous, run.db_id]));
        }
    };

    const restart = async (run: RunSummary) => {
        if (pending) {
            return;
        }
        setPending(true);
        // The chosen model rides the body when picked; the pin chain resolves
        // it when not (the empty choice omits the key entirely).
        const body = model === '' ? { run_id: run.db_id } : { run_id: run.db_id, model };
        const ok = await performAction(
            `/api/tickets/${encodeURIComponent(reference)}/restart-session`,
            { method: 'POST', body: JSON.stringify(body) },
            `Could not start a new session for ${reference} ({status}).`,
        );
        setPending(false);
        if (ok) {
            setOpen(false);
            router.reload();
        }
    };

    const choices = modelChoices(agents, opencodeModel);

    return (
        <div className="relative" ref={container}>
            <button
                type="button"
                onClick={() => setOpen((value) => !value)}
                aria-expanded={open}
                aria-label={`Manage sessions for ${reference}`}
                title="Session management — reconnect or restart this ticket's agent sessions"
                data-testid={`launch-control-${reference}`}
                className="inline-flex items-center justify-center rounded border border-zinc-300 p-1.5 text-zinc-600 hover:bg-zinc-100 disabled:opacity-50 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
            >
                <RocketIcon />
            </button>

            {/* LEFT-anchored (not right-0 like HistoryDropdown): the rocket
                sits mid-card, so a right-anchored w-80 menu overflows the
                VIEWPORT's left edge on the first column — unreachable (the
                board's overflow-x-auto container cannot scroll past 0).
                Left-anchored, the menu extends RIGHT: reachable on every
                column (the right columns' overflow extends the board
                container's scrollable area, which scrolls into view). */}
            {open && (
                <div
                    data-testid={`session-menu-${reference}`}
                    className="absolute left-0 z-20 mt-1 w-80 rounded-lg border border-zinc-200 bg-white shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
                >
                    <div className="max-h-96 overflow-y-auto p-3">
                        <p className="text-xs font-semibold text-zinc-700 dark:text-zinc-200">Sessions — {reference}</p>

                        {runs.length === 0 ? (
                            <p className="mt-2 text-xs text-zinc-500 dark:text-zinc-400">
                                No runs recorded yet — runs appear when the pipeline spawns agents for this ticket.
                            </p>
                        ) : (
                            <ul className="mt-2 space-y-2">
                                {runs.map((run) => (
                                    <li
                                        key={run.db_id}
                                        data-testid={`session-menu-run-${run.db_id}`}
                                        className="rounded border border-zinc-100 p-2 dark:border-zinc-800"
                                    >
                                        <div className="flex items-baseline gap-1.5">
                                            <span className="text-xs font-medium text-zinc-700 dark:text-zinc-200">
                                                {run.owning ? 'Owning run' : run.role}
                                            </span>
                                            <span
                                                className="rounded bg-zinc-100 px-1 text-[10px] text-zinc-500 dark:bg-zinc-800 dark:text-zinc-400"
                                                title="The run's liveness status"
                                            >
                                                {run.status}
                                            </span>
                                        </div>
                                        <p className="mt-0.5 break-words text-[11px] text-zinc-500 dark:text-zinc-400">
                                            Session:{' '}
                                            <span className="font-mono">
                                                {run.has_session ? run.session_name : 'none on record'}
                                            </span>{' '}
                                            · Tab: {run.has_tab ? 'open' : 'none'}
                                        </p>
                                        {refused.includes(run.db_id) && (
                                            <p className="mt-1 text-[11px] text-amber-700 dark:text-amber-400">
                                                Reconnect refused — the session is unavailable. Start a new session
                                                instead.
                                            </p>
                                        )}
                                        <div className="mt-1.5 flex items-center gap-1.5">
                                            <button
                                                type="button"
                                                onClick={() => reconnect(run)}
                                                disabled={pending || !run.has_session}
                                                title={
                                                    run.has_session
                                                        ? "Restore the herdr tab binding of this run's OpenCode session — no new session, no prompt"
                                                        : 'No session on record — start a new session instead'
                                                }
                                                data-testid={`reconnect-run-${run.db_id}`}
                                                className="rounded border border-zinc-300 px-1.5 py-0.5 text-[11px] text-zinc-600 hover:bg-zinc-100 disabled:opacity-50 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
                                            >
                                                Reconnect
                                            </button>
                                            <button
                                                type="button"
                                                onClick={() => restart(run)}
                                                disabled={pending}
                                                title="Start a fresh session for this run — re-paired as a new run record carrying the ticket history; the old run record stays"
                                                data-testid={`restart-run-${run.db_id}`}
                                                className="rounded border border-zinc-300 px-1.5 py-0.5 text-[11px] text-zinc-600 hover:bg-zinc-100 disabled:opacity-50 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
                                            >
                                                Start new session
                                            </button>
                                        </div>
                                    </li>
                                ))}
                            </ul>
                        )}

                        {/* The model choice for restarts (D6 — the pin chain's
                            sources: the registry's pins + the global default). */}
                        <label className="mt-3 block text-[11px] text-zinc-500 dark:text-zinc-400">
                            Model for new sessions
                            <select
                                value={model}
                                onChange={(event) => setModel(event.target.value)}
                                disabled={pending}
                                data-testid={`session-menu-model-${reference}`}
                                className="mt-0.5 w-full rounded border border-zinc-300 bg-white px-1.5 py-1 text-[11px] text-zinc-700 disabled:opacity-50 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200"
                            >
                                {choices.map((choice) => (
                                    <option key={choice.value} value={choice.value} title={choice.title}>
                                        {choice.label}
                                    </option>
                                ))}
                            </select>
                        </label>
                    </div>

                    {/* The endpoint display (D7): the single global OpenCode
                        URL, READ-ONLY — per-session endpoint choice is
                        multi-node routing, out of scope (flagged in the
                        change's report). */}
                    <div
                        data-testid="session-menu-endpoint"
                        className="border-t border-zinc-200 px-3 py-2 text-[11px] text-zinc-500 dark:border-zinc-700 dark:text-zinc-400"
                        title="The single global OpenCode endpoint (read-only) — kanbyte talks to one OpenCode server; per-session endpoint choice is out of scope"
                    >
                        Endpoint (read-only): <span className="font-mono">{opencodeApiUrl}</span>
                    </div>
                </div>
            )}
        </div>
    );
}
