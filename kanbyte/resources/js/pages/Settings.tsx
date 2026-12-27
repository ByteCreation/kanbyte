import { Head, router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { ActionToasts } from '../components/board/ActionToasts';
import { MoonIcon, SunIcon, XIcon } from '../components/board/icons';
import { performAction, reportActionError } from '../lib/boardActions';
import { useTheme } from '../lib/theme';
import { useEventStream } from '../hooks/useEventStream';
import type { AgentRegistryEntry } from '../types/board';
import type { DiscoveredModel, ModelDiscovery, SettingResource, StagePromptResource } from '../types/settings';

// The Settings page (add-settings-page task 6.1; redesign-settings-page):
// the master-detail shell the owner's reference prescribes — a vertical
// section nav (one item per registry GROUP, in registry order, data-driven so
// new groups are additive per add-settings-page D6) + one pane per section
// (heading = the group label, helper line = the group's description when the
// registry carries one).
//
// Editing is draft-then-save (redesign-settings-page D3): every field renders
// as an editable draft from the start (input/select per the item's type — no
// read-then-Edit toggle); ONE sticky action bar (refine-settings-ux-and-
// prompt-variables item 5 — always visible, on EVERY section) carries Cancel
// (discards the ACTIVE section's drafts — client state only, no requests) +
// Save (section-aware: registry items fire ONE `PUT /api/settings/{key}` per
// changed item — one `config_changed` event per changed key, the audit stays
// per-key; the Prompts pane fires ONE `PUT /api/prompts/{stage}` per changed
// stage (content + model) — no event; on partial failure the successful saves stand and
// the failed field's error toasts through the shared channel while its draft
// stays for correction). The per-row Clear override stays a
// DELETE (a distinct operation from editing; shown only while source=file —
// it removes the kanbyte.env entry), gated behind the destructive-act
// confirmation (refine-settings-ux-and-prompt-variables item 2 — the settings
// ADDED requirement; the same gate covers the Prompts pane's Restore default).
//
// The settings-local filter (D4) narrows the nav + the pane contents to the
// matching items (label / key / effective value, case-insensitive); sections
// without a match leave the nav while filtering is active.
//
// Sections are deep-linkable (add-developer-section-deep-links D3): the URL's
// `?section=<slug>` param addresses a section (the slug is the group's
// existing testid slug — exact, case-sensitive match). A matching slug
// activates that section on landing; missing/unknown falls back to the
// default first group, no error. A nav click syncs the URL via history
// REPLACE (other query params preserved; no history entry, no server
// round-trip); the page NEVER rewrites the URL on mount — a clean /settings
// visit stays clean. The server ignores the param: the selection (and its
// URL reflection) stays client state; saves preserve it (router.reload keeps
// the URL + the client-state preservation keeps the pane open).
//
// Kept from the single-list page (add-settings-page): effective value +
// source badge (file/env/default — add-file-driven-config D4: the db tier
// retired, secrets stay env-only valueless) + validation + take-effect per
// item; secrets (D5) listed valueless with the "edit via environment" note;
// the KanByte brand top-left with the close-x as the SOLE exit (item 3 — the
// "← Board" button is removed); the theme row in Appearance (server-backed —
// the head script is untouched). The parity surface is unchanged: the same
// three endpoints (plus the two add-file-driven-config additions: the model
// discovery proxy + the flush-cache endpoint).
//
// Thin client (decision 9): the list is the server-resolved prop (identical
// shape to GET /api/settings); a successful save reloads the page so the
// server stays the source of truth (the board's reload pattern). Failures
// surface through the shared action-toast channel (lib/boardActions).
//
// The Agents group (add-agent-registry) renders its registry table + inline
// add/edit/disable inside the shell — the shell is GROUP-AGNOSTIC; the
// registry CRUD keeps its own controls and endpoints.

interface Props {
    settings: SettingResource[];
    /** The agent registry (add-agent-registry; single fetch): the Agents
     * group's rows + the `agent.default_assigned` choice's enabled-pool
     * options. */
    agents: AgentRegistryEntry[];
    /** The six stages in flow order, resolved through the prompts endpoints'
     * file resolver (add-stage-prompt-files 4.2): the dedicated Prompts
     * section's rows (the internal prop key `stage_prompts` stays — F4: the
     * rename is display-only) — the identical `GET /api/prompts` wire shape. */
    stage_prompts: StagePromptResource[];
}

/** The source badge's look — file (a kanbyte.env entry exists) reads as the
 *  active tier; env/default are the fallbacks (the env tier only remains for
 *  the valueless secret rows — add-file-driven-config D4). */
const SOURCE_STYLES: Record<SettingResource['source'], string> = {
    file: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-900 dark:text-emerald-200',
    env: 'bg-zinc-100 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300',
    default: 'bg-zinc-100 text-zinc-500 dark:bg-zinc-800 dark:text-zinc-400',
};

/** The group name's testid slug ('Agent runtime' → 'agent-runtime'). */
function slug(group: string): string {
    return group.toLowerCase().replace(/\s+/g, '-');
}

/** The item's display text — 'unset' when the value is null (the theme
 *  follows the OS; the pin chain falls through). Used for the filter's
 *  effective-value matching. */
function formatValue(setting: SettingResource): string {
    if (setting.value === null) {
        return 'unset';
    }
    return String(setting.value);
}

/** The draft's base text for a resolved value: the string form, '' when
 *  unset (the select shows its disabled "unset" placeholder). */
function resolvedText(setting: SettingResource): string {
    return setting.value === null ? '' : String(setting.value);
}

/** The select vocabulary for a choice/boolean item (null = free text):
 *  booleans are true/false, the theme is light/dark, the default-assigned
 *  choice lists the enabled pool (add-agent-registry; every other choice key
 *  keeps its fixed vocabulary). */
function selectOptionsFor(setting: SettingResource, poolNames: string[]): string[] | null {
    if (setting.type === 'boolean') {
        return ['true', 'false'];
    }
    if (setting.key === 'agent.default_assigned') {
        return poolNames;
    }
    if (setting.type === 'choice') {
        return ['light', 'dark'];
    }
    return null;
}

/** The destructive-act confirmation control (refine-settings-ux-and-prompt-variables
 *  item 2 — the settings ADDED requirement "Destructive actions require
 *  confirmation"; the board red-X popup, components/board/DeleteControl.tsx,
 *  is the canonical instance this mirrors): a trigger opens a popup — heading
 *  + what-will-be-destroyed description + Cancel + the destructive (red)
 *  confirm. Dismissing (Cancel / outside click / Escape) makes NO call and
 *  emits NO event; confirming runs `onConfirm` — on a true return the popup
 *  closes (the caller reloads); on false the shared toast already carries the
 *  reason and the popup STAYS OPEN for correction. The settings surfaces
 *  (Restore default, Clear override) are instances; future destructive
 *  surfaces cite this pattern (GLOSSARY "Destructive action confirmation"). */
function DestructiveConfirm({
    triggerTestId,
    triggerLabel,
    triggerTitle,
    triggerClassName,
    popupTestId,
    heading,
    description,
    confirmLabel,
    pendingLabel,
    pending,
    onConfirm,
}: {
    triggerTestId: string;
    triggerLabel: string;
    triggerTitle: string;
    triggerClassName: string;
    popupTestId: string;
    heading: string;
    description: string;
    confirmLabel: string;
    pendingLabel: string;
    pending: boolean;
    /** The destructive action — returns true on success (the popup closes);
     *  false on failure (the caller's performAction already toasted). */
    onConfirm: () => Promise<boolean>;
}) {
    const [open, setOpen] = useState(false);
    const container = useRef<HTMLDivElement>(null);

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

    const confirm = async () => {
        if (pending) {
            return;
        }
        const ok = await onConfirm();
        if (ok) {
            setOpen(false);
        }
    };

    return (
        <div className="relative" ref={container}>
            <button
                type="button"
                onClick={() => setOpen((value) => !value)}
                aria-expanded={open}
                data-testid={triggerTestId}
                title={triggerTitle}
                className={triggerClassName}
            >
                {triggerLabel}
            </button>

            {open && (
                <div
                    data-testid={popupTestId}
                    className="absolute right-0 top-full z-20 mt-1 w-72 space-y-2 rounded-lg border border-zinc-200 bg-white p-3 shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
                >
                    <p className="text-xs font-medium text-zinc-700 dark:text-zinc-200">{heading}</p>
                    <p className="text-[11px] text-zinc-500 dark:text-zinc-400">{description}</p>
                    <div className="flex justify-end gap-2">
                        <button
                            type="button"
                            onClick={() => setOpen(false)}
                            className="rounded px-2 py-1 text-xs text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800"
                        >
                            Cancel
                        </button>
                        <button
                            type="button"
                            onClick={() => void confirm()}
                            disabled={pending}
                            className="rounded bg-red-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-red-700 disabled:opacity-50"
                        >
                            {pending ? pendingLabel : confirmLabel}
                        </button>
                    </div>
                </div>
            )}
        </div>
    );
}

/** One settings row (restructure-settings-rows D2): the item's NAME on the
 *  LEFT (label + key chip + source/secret badges as secondary metadata) with
 *  its editable control on the RIGHT (secret rows: NO control — line 3
 *  carries the env note), the visible description line beneath (D6), and the
 *  metadata line (validation · built-in default · take-effect). `poolNames`
 *  is the enabled agent registry names — the choice options of the
 *  `agent.default_assigned` key (add-agent-registry). The draft starts at
 *  (and reverts to) the resolved effective value; `filtering` marks the row
 *  as a filter match (highlighted). */
function SettingDraft({
    setting,
    poolNames,
    discovery,
    draft,
    onDraftChange,
    filtering,
}: {
    setting: SettingResource;
    poolNames: string[];
    /** The `GET /api/models` discovery (add-file-driven-config D8) — feeds the
     *  `opencode_model` row's discovered-models picker; null while the fetch
     *  is in flight or degraded (the manual entry stays available — never a
     *  dead end). */
    discovery: ModelDiscovery | null;
    draft: string;
    onDraftChange: (key: string, value: string) => void;
    filtering: boolean;
}) {
    const resolved = resolvedText(setting);
    const options = selectOptionsFor(setting, poolNames);
    // The select's options: the type's vocabulary. An UNSET value adds a
    // disabled "unset" placeholder (unset is a state, not a writable value —
    // clearing an override goes through Clear override); a resolved value the
    // vocabulary no longer carries (a stale pick) stays visible as-is.
    const optionValues =
        options === null
            ? null
            : resolved === ''
              ? ['', ...options]
              : options.includes(resolved)
                ? options
                : [resolved, ...options];

    // Clear override (DELETE /api/settings/{key}) — a destructive act gated
    // behind the confirmation dialog (the settings ADDED requirement): the
    // dialog names the key + the kanbyte.env entry's removal + the fallback +
    // the manual re-entry (no in-app undo). Dismissal fires NOTHING.
    const [clearing, setClearing] = useState(false);
    const clear = async (): Promise<boolean> => {
        setClearing(true);
        const cleared = await performAction(
            `/api/settings/${setting.key}`,
            { method: 'DELETE' },
            `Could not reset ${setting.key} ({status}).`,
        );
        setClearing(false);
        if (cleared) {
            router.reload();
        }
        return cleared;
    };

    // The discovered-models picker's options (add-file-driven-config D8):
    // the listing + the server's default (when readable and not already
    // listed) — the pick writes the draft as `providerID/modelID` (the pin
    // format the registry validates); the manual entry stays alongside.
    const modelPickerOptions = ((): DiscoveredModel[] | null => {
        if (setting.key !== 'opencode_model' || discovery === null) {
            return null;
        }
        const listed = discovery.models;
        const fallback = discovery.default;
        const defaultModel: DiscoveredModel | null =
            fallback !== null && typeof fallback['providerID'] === 'string' && typeof fallback['modelID'] === 'string'
                ? {
                      providerID: fallback['providerID'],
                      modelID: fallback['modelID'],
                      name: typeof fallback['name'] === 'string' ? fallback['name'] : null,
                  }
                : null;
        const known = (model: DiscoveredModel): boolean =>
            model.providerID === defaultModel?.providerID && model.modelID === defaultModel?.modelID;
        return defaultModel !== null && !listed.some(known) ? [...listed, defaultModel] : listed;
    })();
    // The selected model + its FULL label (refine-settings-ux-and-prompt-
    // variables item 4): the closed select truncates (min-w-0 + max-w bound),
    // so the title carries the full option text — the open dropdown keeps it
    // natively (its popup is not width-bound by the control).
    const modelLabel = (model: DiscoveredModel): string =>
        model.name !== null
            ? `${model.name} (${model.providerID}/${model.modelID})`
            : `${model.providerID}/${model.modelID}`;
    const selectedModel = modelPickerOptions?.find((model) => `${model.providerID}/${model.modelID}` === draft);

    return (
        <li
            data-testid={`settings-row-${setting.key}`}
            data-match={filtering ? 'true' : undefined}
            className={`flex flex-col gap-2 border-b border-zinc-100 py-3 last:border-b-0 dark:border-zinc-800 ${
                filtering ? 'bg-amber-50 dark:bg-amber-950/30' : ''
            }`}
        >
            {/* Line 1 (restructure-settings-rows D2): the NAME left (label +
                key chip + badges) with the editable control RIGHT; secret
                rows carry NO control (line 3 carries the env note). */}
            <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium">{setting.label}</span>
                <code className="text-xs text-zinc-500 dark:text-zinc-400">{setting.key}</code>
                <span
                    className={`rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide ${SOURCE_STYLES[setting.source]}`}
                    title={`This value comes from the ${setting.source} tier (kanbyte.env → built-in default)`}
                >
                    {setting.source}
                </span>
                {setting.secret && (
                    <span className="rounded bg-amber-100 px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-amber-800 dark:bg-amber-900 dark:text-amber-200">
                        secret
                    </span>
                )}
                {!setting.secret && (
                    <span className="ml-auto flex flex-wrap items-center gap-2">
                        {optionValues !== null ? (
                            // Item 4: the closed select never exceeds the card —
                            // min-w-0 (the flex row's automatic minimum) + a
                            // max-w bound + truncation of the visible text; the
                            // open dropdown + the title keep the full option.
                            <select
                                value={draft}
                                onChange={(event) => onDraftChange(setting.key, event.target.value)}
                                className="min-w-0 max-w-64 truncate rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                                aria-label={`${setting.label} value`}
                                title={draft === '' ? 'unset' : draft}
                            >
                                {optionValues.map((option) => (
                                    <option key={option} value={option} disabled={option === ''}>
                                        {option === '' ? 'unset' : option}
                                    </option>
                                ))}
                            </select>
                        ) : (
                            <input
                                type="text"
                                value={draft}
                                onChange={(event) => onDraftChange(setting.key, event.target.value)}
                                className="w-64 rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                                aria-label={`${setting.label} value`}
                            />
                        )}
                        {/* The discovered-models picker (add-file-driven-config
                            D8): alongside manual entry — the pick writes the
                            draft as `providerID/modelID` (the pin format the
                            registry validates); Save PUTs it like any draft. */}
                        {modelPickerOptions !== null && (
                            // Item 4: same constraint as the option-value
                            // select — a long discovered-model name must never
                            // push the closed control past the card (the
                            // screenshot's failure case); the open dropdown +
                            // the title carry the full option text.
                            <select
                                value={selectedModel !== undefined ? draft : ''}
                                onChange={(event) => {
                                    if (event.target.value !== '') {
                                        onDraftChange(setting.key, event.target.value);
                                    }
                                }}
                                data-testid="settings-model-picker"
                                className="min-w-0 max-w-64 truncate rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                                aria-label="Pick a discovered model"
                                title={
                                    selectedModel !== undefined
                                        ? modelLabel(selectedModel)
                                        : "Pick from the OpenCode server's discovered models"
                                }
                            >
                                <option value="">Pick a discovered model…</option>
                                {modelPickerOptions.map((model) => (
                                    <option
                                        key={`${model.providerID}/${model.modelID}`}
                                        value={`${model.providerID}/${model.modelID}`}
                                    >
                                        {modelLabel(model)}
                                    </option>
                                ))}
                            </select>
                        )}
                        {setting.source === 'file' && (
                            <DestructiveConfirm
                                triggerTestId={`settings-clear-${setting.key}`}
                                triggerLabel="Clear override"
                                triggerTitle="Remove the kanbyte.env entry — the value falls back to the built-in default"
                                triggerClassName="rounded px-3 py-1 text-sm text-red-600 hover:bg-red-50 dark:text-red-400 dark:hover:bg-red-950"
                                popupTestId={`settings-clear-confirm-${setting.key}`}
                                heading={`Clear the override for ${setting.key}?`}
                                description={`The kanbyte.env entry for ${setting.key} will be REMOVED — the value falls back to the built-in default. There is no in-app undo: re-entering the value is manual.`}
                                confirmLabel="Remove the entry"
                                pendingLabel="Clearing…"
                                pending={clearing}
                                onConfirm={clear}
                            />
                        )}
                    </span>
                )}
            </div>

            {/* Line 2 (D2/D6): the visible description — what the setting
                does, left-aligned beneath the name/control row. */}
            <p className="text-sm text-zinc-500 dark:text-zinc-400">{setting.description}</p>

            {/* Line 3 (D2): the metadata line — validation · built-in default
                (when present) · take-effect (moved here from line 1). Secret
                rows lead with the env note; their validation rides this line
                ONCE (the old layout rendered it twice — the note paragraph
                AND the metadata paragraph). */}
            <p className="text-xs text-zinc-500 dark:text-zinc-400">
                {setting.secret && 'Set via environment; not editable here · '}
                {setting.validation}
                {setting.env_default !== null && (
                    <span className="text-zinc-400 dark:text-zinc-500">
                        {' '}
                        · built-in default: {String(setting.env_default)}
                    </span>
                )}
                <span title="How the item takes effect"> · {setting.takes_effect}</span>
            </p>

            {/* The discovery warning (add-file-driven-config D8 graceful
                ladder): unreachable server / empty-for-entered-dir — the UI
                says so; manual entry stays available (never a dead end). */}
            {setting.key === 'opencode_model' && discovery?.warning != null && (
                <p data-testid="settings-model-warning" className="text-xs text-amber-700 dark:text-amber-400">
                    {discovery.warning} Manual entry stays available — type providerID/modelID above.
                </p>
            )}
        </li>
    );
}

/** One agent registry row (add-agent-registry): name + role + the optional
 *  pin/icon + the pool flag, with inline edit (role/model/icon), the
 *  enable/disable toggle, and a two-step remove — all through the CRUD parity
 *  endpoints, reload after every write (the thin-client pattern). */
function AgentRow({ agent }: { agent: AgentRegistryEntry }) {
    const [editing, setEditing] = useState(false);
    const [role, setRole] = useState(agent.role);
    const [model, setModel] = useState(agent.model ?? '');
    const [icon, setIcon] = useState(agent.icon ?? '');
    const [confirmingRemove, setConfirmingRemove] = useState(false);
    const [pending, setPending] = useState(false);

    const endpoint = `/api/agents/${encodeURIComponent(agent.name)}`;

    const save = async () => {
        setPending(true);
        // The framework's merge-update: every field is sent — role sets
        // (a blank stays Missing = keep), an empty model/icon CLEARS the
        // stored value (null), a value replaces it.
        const saved = await performAction(
            endpoint,
            { method: 'PATCH', body: JSON.stringify({ role, model, icon }) },
            `Could not save agent ${agent.name} ({status}).`,
        );
        setPending(false);
        if (saved) {
            setEditing(false);
            router.reload();
        }
    };

    const toggleEnabled = async () => {
        setPending(true);
        const ok = await performAction(
            endpoint,
            { method: 'PATCH', body: JSON.stringify({ enabled: !agent.enabled }) },
            `Could not update agent ${agent.name} ({status}).`,
        );
        setPending(false);
        if (ok) {
            router.reload();
        }
    };

    const remove = async () => {
        setPending(true);
        const ok = await performAction(
            endpoint,
            { method: 'DELETE' },
            `Could not remove agent ${agent.name} ({status}).`,
        );
        setPending(false);
        if (ok) {
            router.reload();
        }
    };

    return (
        <li
            data-testid={`agents-row-${agent.name}`}
            className="flex flex-col gap-2 border-b border-zinc-100 py-3 last:border-b-0 dark:border-zinc-800"
        >
            <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium">{agent.name}</span>
                <span className="text-sm text-zinc-600 dark:text-zinc-300">{agent.role}</span>
                {!agent.enabled && (
                    <span className="rounded bg-zinc-100 px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-zinc-500 dark:bg-zinc-800 dark:text-zinc-400">
                        disabled
                    </span>
                )}
                <span
                    className="ml-auto text-xs text-zinc-500 dark:text-zinc-400"
                    title="The optional model pin + icon"
                >
                    {agent.model ?? 'no pin'} · {agent.icon ?? 'no icon'}
                </span>
            </div>

            {editing ? (
                <div className="flex flex-wrap items-center gap-2">
                    <input
                        type="text"
                        value={role}
                        onChange={(event) => setRole(event.target.value)}
                        placeholder="Role (required)"
                        aria-label={`Role of ${agent.name}`}
                        className="w-48 rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                    />
                    <input
                        type="text"
                        value={model}
                        onChange={(event) => setModel(event.target.value)}
                        placeholder="Model pin (providerID/modelID, empty clears)"
                        aria-label={`Model pin of ${agent.name}`}
                        className="w-64 rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                    />
                    <input
                        type="text"
                        value={icon}
                        onChange={(event) => setIcon(event.target.value)}
                        placeholder="Icon (glyph key or URL, empty clears)"
                        aria-label={`Icon of ${agent.name}`}
                        className="w-56 rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                    />
                    <button
                        type="button"
                        onClick={save}
                        disabled={pending || role.trim() === ''}
                        data-testid={`agents-save-${agent.name}`}
                        className="rounded bg-zinc-900 px-3 py-1 text-sm font-medium text-white hover:bg-zinc-700 disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                    >
                        Save
                    </button>
                    <button
                        type="button"
                        onClick={() => {
                            setRole(agent.role);
                            setModel(agent.model ?? '');
                            setIcon(agent.icon ?? '');
                            setEditing(false);
                        }}
                        className="rounded px-3 py-1 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
                    >
                        Cancel
                    </button>
                </div>
            ) : (
                <div className="flex flex-wrap items-center gap-2">
                    <button
                        type="button"
                        onClick={() => setEditing(true)}
                        data-testid={`agents-edit-${agent.name}`}
                        className="rounded px-2 py-0.5 text-xs font-medium text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
                        aria-label={`Edit agent ${agent.name}`}
                    >
                        Edit
                    </button>
                    <button
                        type="button"
                        onClick={toggleEnabled}
                        disabled={pending}
                        data-testid={`agents-toggle-${agent.name}`}
                        className="rounded px-2 py-0.5 text-xs font-medium text-zinc-600 hover:bg-zinc-100 disabled:opacity-50 dark:text-zinc-300 dark:hover:bg-zinc-800"
                        aria-label={agent.enabled ? `Disable agent ${agent.name}` : `Enable agent ${agent.name}`}
                        title={
                            agent.enabled
                                ? 'Remove from the available-agents pool (the row stays)'
                                : 'Add back to the available-agents pool'
                        }
                    >
                        {agent.enabled ? 'Disable' : 'Enable'}
                    </button>
                    {confirmingRemove ? (
                        <>
                            <button
                                type="button"
                                onClick={remove}
                                disabled={pending}
                                data-testid={`agents-remove-confirm-${agent.name}`}
                                className="rounded bg-red-600 px-2 py-0.5 text-xs font-medium text-white hover:bg-red-500 disabled:opacity-50"
                            >
                                {pending ? 'Removing…' : 'Confirm remove'}
                            </button>
                            <button
                                type="button"
                                onClick={() => setConfirmingRemove(false)}
                                className="rounded px-2 py-0.5 text-xs text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800"
                            >
                                Cancel
                            </button>
                        </>
                    ) : (
                        <button
                            type="button"
                            onClick={() => setConfirmingRemove(true)}
                            data-testid={`agents-remove-${agent.name}`}
                            className="rounded px-2 py-0.5 text-xs font-medium text-red-600 hover:bg-red-50 dark:text-red-400 dark:hover:bg-red-950"
                            aria-label={`Remove agent ${agent.name}`}
                            title="Hard delete — assignments naming this agent degrade to the fallback (no FK)"
                        >
                            Remove
                        </button>
                    )}
                </div>
            )}
        </li>
    );
}

/** The inline add-agent form (add-agent-registry): name + role required, the
 *  optional pin/icon; a new agent joins the pool (enabled default). POSTs
 *  through the parity endpoint and reloads (the thin-client pattern). */
function AddAgentForm() {
    const [name, setName] = useState('');
    const [role, setRole] = useState('');
    const [model, setModel] = useState('');
    const [icon, setIcon] = useState('');
    const [pending, setPending] = useState(false);

    const add = async () => {
        setPending(true);
        const created = await performAction(
            '/api/agents',
            {
                method: 'POST',
                body: JSON.stringify({ name, role, model, icon }),
            },
            'Could not add the agent ({status}).',
        );
        setPending(false);
        if (created) {
            router.reload();
        }
    };

    return (
        <div
            data-testid="agents-add-form"
            className="mt-3 flex flex-wrap items-center gap-2 rounded-lg border border-dashed border-zinc-300 px-4 py-3 dark:border-zinc-700"
        >
            <input
                type="text"
                value={name}
                onChange={(event) => setName(event.target.value)}
                placeholder="Name (unique)"
                aria-label="New agent name"
                className="w-40 rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
            />
            <input
                type="text"
                value={role}
                onChange={(event) => setRole(event.target.value)}
                placeholder="Role (required)"
                aria-label="New agent role"
                className="w-48 rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
            />
            <input
                type="text"
                value={model}
                onChange={(event) => setModel(event.target.value)}
                placeholder="Model pin (optional)"
                aria-label="New agent model pin"
                className="w-56 rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
            />
            <input
                type="text"
                value={icon}
                onChange={(event) => setIcon(event.target.value)}
                placeholder="Icon (optional)"
                aria-label="New agent icon"
                className="w-44 rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
            />
            <button
                type="button"
                onClick={add}
                disabled={pending || name.trim() === '' || role.trim() === ''}
                data-testid="agents-add"
                className="rounded bg-zinc-900 px-3 py-1 text-sm font-medium text-white hover:bg-zinc-700 disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
            >
                {pending ? 'Adding…' : 'Add agent'}
            </button>
        </div>
    );
}

/** The dedicated Prompts section's nav name (add-stage-prompt-files; renamed
 *  to "Prompts" by refine-settings-prompts-and-stage-models item 4 — F4: the
 *  DISPLAY label only; the capability name `stage-prompts`, the internal
 *  testids, and the requirement identifier all stay). Rendered before
 *  Developer (the Developer-last invariant — the settings shell's MODIFIED
 *  requirement). A DEDICATED (non-registry) section: prompts are the project's
 *  files, not kanbyte.env entries, so the section carries no `SettingKey` and
 *  its saves fire no `config_changed` event — the project's git history IS the
 *  version log. */
const STAGE_PROMPTS_SECTION = 'Prompts';

/** One stage's row (add-stage-prompt-files 4.1; refine-settings-prompts-and-
 *  stage-models 5.2): the source badge, a markdown editor, the per-stage MODEL
 *  selector, and Restore default (`POST /api/prompts/{stage}/restore-default`,
 *  gated behind the destructive-act confirmation — refine-settings-ux-and-
 *  prompt-variables item 2). The row's EDITS ride the PAGE-LEVEL draft maps
 *  and save through the sticky action bar (item 5 — ONE `PUT /api/prompts/{stage}`
 *  per changed stage; the per-row Save is gone). The prompts parity endpoints
 *  (no human-only path), the same thin-client pattern as the registry rows:
 *  reload after every write, failures toast through the shared channel and the
 *  draft stays for correction. */
function StagePromptRow({
    prompt,
    filtering,
    draft,
    modelDraft,
    discovery,
    onDraftChange,
    onModelDraftChange,
}: {
    prompt: StagePromptResource;
    filtering: boolean;
    /** The page-level draft (item 5): null until the user edits (null-following
     *  — the editor shows the resolved content). */
    draft: string | null;
    /** The page-level MODEL draft (task 5.2): an absent key follows the
     *  resolved model (null = unset); a string is the explicit pick; `''` is
     *  the explicit "Use default" (unset) choice. */
    modelDraft: string | null | undefined;
    /** The SHARED page-level `GET /api/models` discovery (task 5.2 — no
     *  second fetch): the selector's options; null while in flight or degraded
     *  (the "Use default" option stays — never a dead end). */
    discovery: ModelDiscovery | null;
    /** Writes the page-level draft (null CLEARS it — a successful restore
     *  resets the row to the restored stock). */
    onDraftChange: (stage: string, value: string | null) => void;
    /** Writes the page-level model draft (`''` = explicit unset). */
    onModelDraftChange: (stage: string, value: string | null) => void;
}) {
    // NULL-FOLLOWING: the editor shows the resolved content until the user
    // edits. A successful restore resets the draft to null, so the post-reload
    // prop content (the restored stock) is what renders; a FAILED save keeps
    // the draft for correction (the sticky bar toasts the refusal and leaves
    // the draft in the page-level map — the registry pane's pattern).
    const value = draft ?? prompt.content;

    // The stage model's current value (task 5.2): the draft when present (the
    // explicit pick — a string — or the explicit "Use default" — `''`), else
    // the resolved model (null = "Use default"). Null-following like the
    // content editor: the selector shows the persisted model until the user
    // picks; a failed save keeps the draft for correction.
    const modelValue = modelDraft !== undefined ? (modelDraft ?? '') : (prompt.model ?? '');
    // The selector's options (task 5.2): "Use default" (the fall-through —
    // always present: the graceful ladder's never-a-dead-end rung) + the
    // DISCOVERED models from the SHARED page-level `GET /api/models` fetch
    // (the D8 option construction: the listing + the server's default when
    // readable and not already listed). A resolved/picked model the listing no
    // longer carries (a stale pick) stays visible as-is (the registry row's
    // pattern). Degraded discovery (null): only "Use default" (+ the stale
    // current) — the hand-edited frontmatter via git stands alongside.
    const modelChoices = ((): { value: string; label: string }[] => {
        const choices: { value: string; label: string }[] = [];
        if (discovery !== null) {
            const listed = discovery.models;
            const fallback = discovery.default;
            const defaultModel: DiscoveredModel | null =
                fallback !== null &&
                typeof fallback['providerID'] === 'string' &&
                typeof fallback['modelID'] === 'string'
                    ? {
                          providerID: fallback['providerID'],
                          modelID: fallback['modelID'],
                          name: typeof fallback['name'] === 'string' ? fallback['name'] : null,
                      }
                    : null;
            const known = (model: DiscoveredModel): boolean =>
                model.providerID === defaultModel?.providerID && model.modelID === defaultModel?.modelID;
            const models = defaultModel !== null && !listed.some(known) ? [...listed, defaultModel] : listed;
            for (const model of models) {
                choices.push({
                    value: `${model.providerID}/${model.modelID}`,
                    label:
                        model.name !== null
                            ? `${model.name} (${model.providerID}/${model.modelID})`
                            : `${model.providerID}/${model.modelID}`,
                });
            }
        }
        if (modelValue !== '' && !choices.some((choice) => choice.value === modelValue)) {
            choices.unshift({ value: modelValue, label: modelValue });
        }
        return choices;
    })();

    // Restore default (POST /api/prompts/{stage}/restore-default) — a
    // destructive act gated behind the confirmation dialog (the settings ADDED
    // requirement). CONTENT-ONLY (F3-i, task 5.4): the dialog says the CONTENT
    // is overwritten with stock, the model selection is PRESERVED, and the
    // content has no in-app undo (the honest git note). Dismissal fires
    // NOTHING. Restore stays PER-ROW (it is not a draft action — item 5).
    const [restoring, setRestoring] = useState(false);
    const restore = async (): Promise<boolean> => {
        setRestoring(true);
        const ok = await performAction(
            `/api/prompts/${prompt.stage}/restore-default`,
            { method: 'POST' },
            `Could not restore the ${prompt.stage} prompt ({status}).`,
        );
        setRestoring(false);
        if (ok) {
            // The stock content lands IN the project file (the file remains —
            // visible and diffable in git, the badge reads `project`) and the
            // model selection SURVIVES (F3-i); the content draft resets so the
            // editor shows the restored stock. The model draft stays an
            // independent dimension (Cancel discards it; the reload re-resolves
            // the preserved model).
            onDraftChange(prompt.stage, null);
            router.reload();
        }
        return ok;
    };

    return (
        <li
            data-testid={`stage-prompt-row-${prompt.stage}`}
            data-match={filtering ? 'true' : undefined}
            className={`flex flex-col gap-2 border-b border-zinc-100 py-3 last:border-b-0 dark:border-zinc-800 ${
                filtering ? 'bg-amber-50 dark:bg-amber-950/30' : ''
            }`}
        >
            <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium capitalize">{prompt.stage}</span>
                <span
                    data-testid={`stage-prompt-source-${prompt.stage}`}
                    className={`rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide ${
                        prompt.source === 'project' ? SOURCE_STYLES.file : SOURCE_STYLES.default
                    }`}
                    title={`This prompt resolves from the ${
                        prompt.source === 'project' ? "project's committed file" : 'embedded stock default'
                    }`}
                >
                    {prompt.source}
                </span>
                {/* The per-stage model selector (task 5.2): a STRUCTURED field
                    (the textarea edits content; the select edits the model —
                    the pick writes `providerID/modelID`, `''` = unset). The
                    same closed-control constraint as the registry's selects
                    (min-w-0 + max-w bound + truncation; the title carries the
                    full value). The visible "Agent" label (owner-directed
                    fold-in — no-delta, bc123a1/869fd2c precedent) sits
                    immediately before the select: it names what the dropdown
                    picks, so "Use default" reads as "use the default agent".
                    The OPTIONS are unchanged. */}
                <span className="ml-auto flex items-center gap-1.5">
                    <span className="text-xs font-medium text-zinc-500 dark:text-zinc-400">Agent</span>
                    <select
                        value={modelValue}
                        onChange={(event) => onModelDraftChange(prompt.stage, event.target.value)}
                        data-testid={`stage-prompt-model-${prompt.stage}`}
                        aria-label={`${prompt.stage} model`}
                        title={
                            modelValue === '' ? 'Use the default model — the spawn pin chain falls through' : modelValue
                        }
                        className="min-w-0 max-w-64 truncate rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                    >
                        <option value="">Use default</option>
                        {modelChoices.map((choice) => (
                            <option key={choice.value} value={choice.value}>
                                {choice.label}
                            </option>
                        ))}
                    </select>
                </span>
            </div>
            <textarea
                value={value}
                onChange={(event) => onDraftChange(prompt.stage, event.target.value)}
                data-testid={`stage-prompt-editor-${prompt.stage}`}
                aria-label={`${prompt.stage} prompt`}
                rows={8}
                spellCheck={false}
                className="w-full rounded border border-zinc-300 bg-white px-2 py-1 font-mono text-xs dark:border-zinc-700 dark:bg-zinc-900"
            />
            {/* The row's only action: Restore default (per-row — item 5 keeps
                it OUT of the sticky bar; it is not a draft action). The EDITS
                save through the bar. */}
            <div className="flex items-center justify-end gap-2">
                <DestructiveConfirm
                    triggerTestId={`stage-prompt-restore-${prompt.stage}`}
                    triggerLabel="Restore default"
                    triggerTitle="Copy kanbyte's embedded stock content into the project file (the file remains — diffable in git; the model selection is preserved)"
                    triggerClassName="rounded px-3 py-1 text-sm text-zinc-600 hover:bg-zinc-100 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-500 disabled:opacity-50 dark:text-zinc-300 dark:hover:bg-zinc-800"
                    popupTestId={`stage-prompt-restore-confirm-${prompt.stage}`}
                    heading={`Restore the ${prompt.stage} prompt?`}
                    description={`The ${prompt.stage} prompt's CONTENT will be OVERWRITTEN with kanbyte's stock default — your model selection is PRESERVED. KanByte offers no undo in-app for the content; if the file is committed to git, you can restore it from its history.`}
                    confirmLabel="Overwrite with stock"
                    pendingLabel="Restoring…"
                    pending={restoring}
                    onConfirm={restore}
                />
            </div>
        </li>
    );
}

/** The dedicated Prompts pane (add-stage-prompt-files 4.1; renamed by
 *  refine-settings-prompts-and-stage-models item 4): the six stages in flow
 *  order — source badge, model selector, markdown editor, Restore default — +
 *  the helper text naming the file location and the version-control story +
 *  the variables reference (static client content, refine-settings-ux-and-
 *  prompt-variables task 2.1). No registry key and no pane footer: the rows
 *  carry the editors + selectors + Restore default; the EDITS save through the
 *  page's sticky action bar (item 5 — ONE `PUT /api/prompts/{stage}` per
 *  changed stage, content + model together, no `config_changed`). */
function StagePromptsPane({
    prompts,
    filtering,
    filter,
    drafts,
    modelDrafts,
    discovery,
    onDraftChange,
    onModelDraftChange,
}: {
    prompts: StagePromptResource[];
    filtering: boolean;
    filter: string;
    /** The page-level prompt drafts (item 5) — the sticky bar saves them. */
    drafts: Record<string, string>;
    /** The page-level MODEL drafts (task 5.2) — the sticky bar saves them
     *  alongside the content (ONE PUT per changed stage carries both). */
    modelDrafts: Record<string, string | null>;
    /** The SHARED page-level `GET /api/models` discovery (task 5.2 — no
     *  second fetch): the rows' model selectors' options. */
    discovery: ModelDiscovery | null;
    /** Writes the page-level content draft (null clears it). */
    onDraftChange: (stage: string, value: string | null) => void;
    /** Writes the page-level model draft (`''` = explicit unset). */
    onModelDraftChange: (stage: string, value: string | null) => void;
}) {
    return (
        <section data-testid="settings-pane-stage-prompts" className="min-w-0 flex-1">
            <h2 className="text-base font-semibold">Prompts</h2>
            <p data-testid="settings-pane-description" className="mt-1 text-sm text-zinc-500 dark:text-zinc-400">
                The stage prompts live in the project's committed files —{' '}
                <code>&lt;project_dir&gt;/kanbyte/prompts/&lt;stage&gt;.md</code> — falling back to kanbyte's embedded
                stock default. Commit these files to keep your customizations: the project's git history IS the version
                log. Edits take effect on the next trigger — no restart. Each stage's model selector picks the model
                that stage spawns on — unset falls through to the default model.
            </p>
            {/* The variables reference (refine-settings-ux-and-prompt-variables
                task 2.1): STATIC client-side content — the three prompt
                variables (token · meaning · category · how-to-include), the
                unknown-token passthrough rule, and the "only these three"
                note. No server prop, no endpoint: documentation, not a write
                path (parity unaffected); a new variable ships with its own
                reference update in the same change. */}
            <details
                data-testid="stage-prompt-variables"
                className="mt-3 rounded-lg border border-zinc-200 bg-white px-4 py-2 dark:border-zinc-800 dark:bg-zinc-900"
            >
                <summary
                    data-testid="stage-prompt-variables-summary"
                    className="cursor-pointer text-sm font-medium text-zinc-700 dark:text-zinc-200"
                >
                    Prompt variables
                </summary>
                <div data-testid="stage-prompt-variables-body" className="mt-2 space-y-2">
                    <div className="rounded border border-zinc-200 px-3 py-2 dark:border-zinc-800">
                        <div className="flex items-center gap-2">
                            <code className="font-mono text-xs font-semibold">{'{ticket_ref}'}</code>
                            <span className="rounded bg-emerald-100 px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-emerald-800 dark:bg-emerald-900 dark:text-emerald-200">
                                substituted at delivery
                            </span>
                        </div>
                        <p className="mt-1 text-xs text-zinc-500 dark:text-zinc-400">
                            The ticket's reference (e.g. KB-12). Include it anywhere you would write the ref — prose or
                            an API path:{' '}
                            <code className="font-mono">
                                {'Working on {ticket_ref}, update /api/tickets/{ticket_ref}.'}
                            </code>{' '}
                            kanbyte replaces the token with the real reference when the prompt is delivered.
                        </p>
                    </div>
                    <div className="rounded border border-zinc-200 px-3 py-2 dark:border-zinc-800">
                        <div className="flex items-center gap-2">
                            <code className="font-mono text-xs font-semibold">{'{todo_id}'}</code>
                            <span className="rounded bg-zinc-100 px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300">
                                literal — runtime
                            </span>
                        </div>
                        <p className="mt-1 text-xs text-zinc-500 dark:text-zinc-400">
                            The runtime todo id — todos are created DURING the stage, so the value does not exist at
                            delivery. The token is delivered as-is; the agent fills it at call time, e.g.{' '}
                            <code className="font-mono">{'PATCH /api/todos/{todo_id}/status'}</code>.
                        </p>
                    </div>
                    <div className="rounded border border-zinc-200 px-3 py-2 dark:border-zinc-800">
                        <div className="flex items-center gap-2">
                            <code className="font-mono text-xs font-semibold">{'{ROLE}'}</code>
                            <span className="rounded bg-zinc-100 px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300">
                                literal — roster naming
                            </span>
                        </div>
                        <p className="mt-1 text-xs text-zinc-500 dark:text-zinc-400">
                            Roster-role naming context — a naming pattern for the ticket's roster members (named at
                            spawn), not a single delivery-time value. The token is delivered as-is, e.g.{' '}
                            <code className="font-mono">{'{ticket_ref} Brief {ROLE}'}</code>.
                        </p>
                    </div>
                    <p className="text-xs text-zinc-500 dark:text-zinc-400">
                        Only these three variables exist. Unknown <code className="font-mono">{'{tokens}'}</code> pass
                        through literally — they are never substituted.
                    </p>
                </div>
            </details>
            {prompts.length === 0 ? (
                <p data-testid="settings-no-matches" className="mt-4 text-sm text-zinc-500 dark:text-zinc-400">
                    No stage prompts match “{filter}”.
                </p>
            ) : (
                <ul
                    data-testid="stage-prompts-list"
                    className="mt-4 rounded-lg border border-zinc-200 bg-white px-4 dark:border-zinc-800 dark:bg-zinc-900"
                >
                    {prompts.map((prompt) => (
                        <StagePromptRow
                            key={prompt.stage}
                            prompt={prompt}
                            filtering={filtering}
                            draft={drafts[prompt.stage] ?? null}
                            modelDraft={modelDrafts[prompt.stage]}
                            discovery={discovery}
                            onDraftChange={onDraftChange}
                            onModelDraftChange={onModelDraftChange}
                        />
                    ))}
                </ul>
            )}
        </section>
    );
}

/** The header's Live indicator (refine-settings-prompts-and-stage-models
 *  item 5 — F5): the board header's treatment VERBATIM (Board.tsx) — green dot
 *  + "Live" while the event stream is connected, amber + "Reconnecting…"
 *  while it reconnects; the title strings + dot classes + text are the board's.
 *  Additive: the board header's pinned order is untouched. */
function LiveIndicator({ connected }: { connected: boolean }) {
    return (
        <span
            className="flex items-center gap-1.5 text-xs text-zinc-500 dark:text-zinc-400"
            title={connected ? 'Live event stream connected' : 'Event stream reconnecting…'}
        >
            <span
                className={`h-2 w-2 rounded-full ${connected ? 'bg-green-500' : 'bg-amber-400'}`}
                aria-hidden="true"
            />
            {connected ? 'Live' : 'Reconnecting…'}
        </span>
    );
}

export default function Settings({ settings, agents, stage_prompts }: Props) {
    // Group in registry order (the server's order — data-driven from the
    // registry; new groups are additive, add-settings-page D6). The pane
    // helper text rides the items' `group_description` (redesign-settings-page
    // D2 — every item of a group carries it); null renders no helper line.
    const groups: { name: string; description: string | null; items: SettingResource[] }[] = [];
    for (const setting of settings) {
        let group = groups.find((entry) => entry.name === setting.group);
        if (!group) {
            group = { name: setting.group, description: setting.group_description, items: [] };
            groups.push(group);
        }
        group.items.push(setting);
    }

    // The enabled pool — the `agent.default_assigned` choice's options (the
    // save validates against it server-side; a stale pick refuses 422 and
    // toasts the pool as the reason).
    const poolNames = agents.filter((entry) => entry.enabled).map((entry) => entry.name);

    // The nav sections (add-stage-prompt-files): the registry groups in
    // registry order PLUS the dedicated Prompts section rendered before
    // Developer (the Developer-last invariant — the settings shell's MODIFIED
    // requirement: dedicated sections follow their own requirements). A
    // missing Developer (never, per the invariant) would append the dedicated
    // section last instead.
    const navSections: { name: string; dedicated: boolean }[] = [];
    let promptsInserted = false;
    for (const group of groups) {
        if (!promptsInserted && group.name === 'Developer') {
            navSections.push({ name: STAGE_PROMPTS_SECTION, dedicated: true });
            promptsInserted = true;
        }
        navSections.push({ name: group.name, dedicated: false });
    }
    if (!promptsInserted) {
        navSections.push({ name: STAGE_PROMPTS_SECTION, dedicated: true });
    }

    // --- shell state (client-side; the ITEMS stay the server-resolved prop) ---
    // The active section initializes from the URL's `section` param (deep
    // links, add-developer-section-deep-links D3): an exact case-sensitive
    // slug match activates that section (a registry group OR the dedicated
    // Prompts section); missing/unknown falls back to the default first
    // section, no error. NO URL write on mount — the URL gains `section` only
    // on the first nav click.
    const [active, setActive] = useState<string>(() => {
        const requested = new URLSearchParams(window.location.search).get('section');
        const match = navSections.find((section) => slug(section.name) === requested);
        return match?.name ?? navSections[0]?.name ?? '';
    });
    const [filter, setFilter] = useState('');
    // The drafts: CHANGED values only, keyed by setting key. A field absent
    // from the map reads its resolved effective value — Cancel drops the
    // pane's entries, Save PUTs the entries that differ from the resolved
    // value. Inertia preserves client state across router.reload(), so a
    // failed field's draft survives the post-save reload for correction.
    const [drafts, setDrafts] = useState<Record<string, string>>({});
    const [saving, setSaving] = useState(false);
    // The prompt drafts (refine-settings-ux-and-prompt-variables item 5): the
    // Prompts pane's content edits, keyed by stage — the sticky bar saves them
    // (ONE `PUT /api/prompts/{stage}` per changed stage). NULL-FOLLOWING per
    // row: an absent key reads the resolved content; a key holds the edited
    // text (null CLEARS it — a successful restore resets the row).
    const [promptDrafts, setPromptDrafts] = useState<Record<string, string>>({});
    // The MODEL drafts (refine-settings-prompts-and-stage-models task 5.2):
    // the second draft dimension of the Prompts pane, keyed by stage. An
    // ABSENT key follows the resolved model (null = unset); a string is the
    // explicit pick; `''` is the explicit "Use default" (unset) choice. A
    // stage is "changed" if its content OR model draft differs from the
    // resolved value — the sticky bar's Save carries BOTH per changed stage.
    const [modelDrafts, setModelDrafts] = useState<Record<string, string | null>>({});

    // The discovered-models listing (add-file-driven-config D8): fetched once
    // on mount (a live query — the listing is NOT cached); the graceful ladder
    // means a failed/degraded fetch leaves the picker empty and manual entry
    // available. The endpoint answers `{models, default, location, warning}`.
    const [discovery, setDiscovery] = useState<ModelDiscovery | null>(null);
    useEffect(() => {
        let cancelled = false;
        fetch('/api/models', { headers: { Accept: 'application/json' } })
            .then((response) => (response.ok ? response.json() : null))
            .then((body: ModelDiscovery | null) => {
                if (!cancelled && body !== null) {
                    setDiscovery(body);
                }
            })
            .catch(() => {
                // Network-level failure only (the endpoint never errors on the
                // server side): the picker stays hidden, manual entry stands.
            });
        return () => {
            cancelled = true;
        };
    }, []);

    // The flush-cache report (add-file-driven-config D3/D8): the Developer
    // group's button re-reads kanbyte.env into the process cache — the ONLY
    // manual re-read path (no file watcher). The report shows what loaded
    // (`reloaded`) + any warnings; flush never hard-fails server-side.
    const [flushing, setFlushing] = useState(false);
    const [flushReport, setFlushReport] = useState<string | null>(null);
    const flushCache = async (): Promise<void> => {
        setFlushing(true);
        try {
            const response = await fetch('/api/settings/flush-cache', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
            });
            const body = (await response.json()) as { reloaded?: boolean; warnings?: string[] };
            if (!response.ok) {
                reportActionError(`Could not flush the config cache (${response.status}).`);
            } else {
                const warnings = body.warnings ?? [];
                const warningLine = warnings.length > 0 ? ` ${warnings.join(' ')}` : '';
                setFlushReport(
                    body.reloaded === true
                        ? `kanbyte.env re-read into the cache.${warningLine}`
                        : `No kanbyte.env file to reload — settings resolve from the built-in defaults.${warningLine}`,
                );
            }
        } catch {
            reportActionError('Network error — the config cache was not flushed.');
        }
        setFlushing(false);
    };

    // The header's theme quick access (add-settings-header-controls D4): the
    // board's contract reused EXACTLY — optimistic flip → PUT
    // /api/settings/theme → revert + surfaced error on failure (lib/theme).
    const { theme, toggle } = useTheme();

    // The SSE connection state (refine-settings-prompts-and-stage-models
    // item 5 — F5): the page subscribes its OWN event stream via the existing
    // hook (a second SSE client — the stream is a read-only per-connection
    // replay with per-connection cursors, so multi-client is tolerated and
    // the subscription carries no side effects). The page reacts to NO event —
    // the header's Live indicator reads the connection state only.
    const { connected } = useEventStream(() => {});

    // The dedicated section owns the pane when active (it has no registry
    // items — `activeGroup` stays undefined for it); otherwise the active
    // registry group (falling back to the first).
    const activeIsPrompts = active === STAGE_PROMPTS_SECTION;
    const activeGroup = activeIsPrompts ? undefined : (groups.find((group) => group.name === active) ?? groups[0]);

    // Nav click: select the section AND sync the URL (deep links, D3) —
    // history REPLACE (section selection is ephemeral client state, not
    // navigation history): no history entry, no server round-trip, other
    // query params preserved. The URL always reflects the current selection.
    const selectSection = (name: string): void => {
        setActive(name);
        const url = new URL(window.location.href);
        url.searchParams.set('section', slug(name));
        window.history.replaceState(null, '', url);
    };

    // --- the settings-local filter (D4): the nav + the pane contents narrow
    // to the matching items (label / key / effective value,
    // case-insensitive); sections without a match leave the nav while
    // filtering is active. ---
    const needle = filter.trim().toLowerCase();
    const filtering = needle !== '';
    const matches = (setting: SettingResource): boolean =>
        setting.label.toLowerCase().includes(needle) ||
        setting.key.toLowerCase().includes(needle) ||
        formatValue(setting).toLowerCase().includes(needle);
    // The dedicated section's rows match on the stage name or the prompt
    // content (the registry rows match label/key/value — the same spirit);
    // like every section, it leaves the nav while filtering when nothing
    // matches (D4).
    const promptsMatch = (prompt: StagePromptResource): boolean =>
        prompt.stage.toLowerCase().includes(needle) || prompt.content.toLowerCase().includes(needle);
    const visibleSections = navSections.filter((section) => {
        if (section.dedicated) {
            return !filtering || stage_prompts.some(promptsMatch);
        }
        const group = groups.find((entry) => entry.name === section.name);
        return !filtering || (group !== undefined && group.items.some(matches));
    });
    const promptsRows = filtering ? stage_prompts.filter(promptsMatch) : stage_prompts;
    const paneItems =
        activeGroup === undefined ? [] : filtering ? activeGroup.items.filter(matches) : activeGroup.items;

    const draftFor = (setting: SettingResource): string => drafts[setting.key] ?? resolvedText(setting);

    const setDraft = (key: string, value: string): void => {
        setDrafts((current) => ({ ...current, [key]: value }));
    };

    // The prompt draft's writer (item 5): null CLEARS the stage's key (a
    // successful restore resets the row to the restored stock); a value sets
    // it (the editor's null-following draft becomes an explicit edit).
    const setPromptDraft = (stage: string, value: string | null): void => {
        setPromptDrafts((current) => {
            const next = { ...current };
            if (value === null) {
                delete next[stage];
            } else {
                next[stage] = value;
            }
            return next;
        });
    };

    // The model draft's writer (task 5.2 — the same mechanics as the content
    // draft): null CLEARS the stage's key (the resolved model follows — a
    // successful save resets the row); a value sets it (`''` = the explicit
    // "Use default" pick).
    const setModelDraft = (stage: string, value: string | null): void => {
        setModelDrafts((current) => {
            const next = { ...current };
            if (value === null) {
                delete next[stage];
            } else {
                next[stage] = value;
            }
            return next;
        });
    };

    // Cancel: discard ALL drafts in the pane — client state only, no requests
    // (the resolved values are untouched).
    const cancelPane = (items: SettingResource[]): void => {
        setDrafts((current) => {
            const next = { ...current };
            for (const item of items) {
                delete next[item.key];
            }
            return next;
        });
    };

    // Save: ONE `PUT /api/settings/{key}` per changed draft (the parity
    // endpoints — one `config_changed` event per changed key, the audit stays
    // per-key). Partial failure: the successful saves stand (the reload
    // re-resolves them); the failed field's error toasts through the shared
    // channel and its draft stays for correction.
    const savePane = async (items: SettingResource[]): Promise<void> => {
        const changed = items.filter((item) => !item.secret && draftFor(item) !== resolvedText(item));
        if (changed.length === 0) {
            return;
        }
        setSaving(true);
        let saved = false;
        for (const item of changed) {
            const ok = await performAction(
                `/api/settings/${item.key}`,
                { method: 'PUT', body: JSON.stringify({ value: drafts[item.key] ?? '' }) },
                `Could not save ${item.key} ({status}).`,
            );
            if (ok) {
                saved = true;
            }
        }
        setSaving(false);
        if (saved) {
            // The server stays the source of truth: the reload re-resolves
            // every item (the page prop carries the new effective values +
            // sources).
            router.reload();
        }
    };

    // Save (Prompts pane — item 5 + task 5.3): ONE `PUT /api/prompts/{stage}`
    // per changed stage, body `{content, model}` (the model rides the file's
    // F1-A frontmatter; `null` = unset — the API's empty-clears convention
    // never applies here: the wire value is a string or null). An UNCHANGED
    // dimension rides its RESOLVED value (a content-only edit preserves the
    // stage's model; a model-only edit preserves the content — the PUT is a
    // whole-file write). The prompts parity endpoints — NO `config_changed`:
    // the project's git history is the version log (the cargo side pins that
    // prompt writes emit no events — tests/api_prompts.rs). Partial failure:
    // the successful saves stand; the failed stage's error toasts through the
    // shared channel and its drafts stay for correction.
    const savePrompts = async (rows: StagePromptResource[]): Promise<void> => {
        if (rows.length === 0) {
            return;
        }
        setSaving(true);
        let saved = false;
        for (const prompt of rows) {
            const content = promptDrafts[prompt.stage] ?? prompt.content;
            const model =
                modelDrafts[prompt.stage] !== undefined
                    ? modelDrafts[prompt.stage] === ''
                        ? null
                        : modelDrafts[prompt.stage]
                    : prompt.model;
            const ok = await performAction(
                `/api/prompts/${prompt.stage}`,
                { method: 'PUT', body: JSON.stringify({ content, model }) },
                `Could not save the ${prompt.stage} prompt ({status}).`,
            );
            if (ok) {
                saved = true;
                // The saved stage's drafts reset: the post-reload prop carries
                // the written content + model.
                setPromptDraft(prompt.stage, null);
                setModelDraft(prompt.stage, null);
            }
        }
        setSaving(false);
        if (saved) {
            router.reload();
        }
    };

    // --- the sticky action bar (item 5): section-aware mechanics. Save
    // commits the ACTIVE section's changed drafts (registry: one PUT per
    // changed item; prompts: one PUT per changed stage — content + model);
    // Cancel discards the active section's drafts (no requests). The bar's
    // Save is disabled when the active section has no changed drafts. ---
    // A stage is "changed" (task 5.2) if its CONTENT or its MODEL draft
    // differs from the resolved value.
    const changedPromptRows = promptsRows.filter((prompt) => {
        const contentDraft = promptDrafts[prompt.stage];
        const contentChanged = contentDraft !== undefined && contentDraft !== prompt.content;
        const modelDraft = modelDrafts[prompt.stage];
        const modelChanged = modelDraft !== undefined && modelDraft !== (prompt.model ?? '');
        return contentChanged || modelChanged;
    });
    const changedRegistryItems =
        activeGroup === undefined
            ? []
            : paneItems.filter((item) => !item.secret && draftFor(item) !== resolvedText(item));
    const hasChanges = activeIsPrompts ? changedPromptRows.length > 0 : changedRegistryItems.length > 0;

    const cancelSection = (): void => {
        if (activeIsPrompts) {
            // Cancel discards BOTH draft dimensions (task 5.3): the content
            // drafts AND the model drafts.
            setPromptDrafts({});
            setModelDrafts({});
        } else if (activeGroup !== undefined) {
            cancelPane(activeGroup.items);
        }
    };

    const saveSection = async (): Promise<void> => {
        if (activeIsPrompts) {
            await savePrompts(changedPromptRows);
        } else {
            await savePane(paneItems);
        }
    };

    return (
        <>
            <Head title="KanByte Settings" />

            <div className="flex min-h-screen flex-col bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
                <header className="flex items-center gap-4 border-b border-zinc-200 bg-white px-6 py-3 dark:border-zinc-800 dark:bg-zinc-900">
                    {/* Left side (refine-settings-ux-and-prompt-variables item
                        3): the KanByte brand — the board header's treatment
                        verbatim — with the "Settings" page label muted beside
                        it (the pane headings stay as they are). The "← Board"
                        button is REMOVED: the close-x (right) is the SOLE exit. */}
                    <h1 className="text-lg font-semibold">KanByte</h1>
                    {/* Live indicator (refine-settings-prompts-and-stage-models
                        item 5 — F5): the board's treatment VERBATIM (title
                        strings + dot classes), matching the board's pinned
                        brand → Live order. The page subscribes its OWN event
                        stream via the existing hook — the stream is a read-only
                        per-connection replay (multi-client tolerated), and the
                        indicator is additive: the board header is untouched. */}
                    <LiveIndicator connected={connected} />
                    <span className="text-sm text-zinc-500 dark:text-zinc-400">Settings</span>
                    {/* Right-aligned control group (add-settings-header-controls
                        D2): the theme toggle, then the close-x FURTHEST right —
                        mirroring the board header's theme-then-gear order. Both
                        buttons reuse the board's icon-button classes verbatim. */}
                    <div className="ml-auto flex items-center gap-3">
                        {/* Theme toggle (D4 — the board's contract verbatim): the
                            icon shows the TARGET (sun → light, moon → dark);
                            aria-pressed IS the dark state; the toggle writes
                            optimistically through PUT /api/settings/theme
                            (revert + toast on failure — lib/theme). */}
                        <button
                            type="button"
                            onClick={toggle}
                            aria-label={theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
                            title={theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
                            aria-pressed={theme === 'dark'}
                            data-testid="settings-theme-toggle"
                            className="inline-flex h-7 w-7 items-center justify-center rounded text-zinc-500 hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
                        >
                            {theme === 'dark' ? <SunIcon /> : <MoonIcon />}
                        </button>
                        {/* Close-x (D3; item 3 reconciled): the project's
                            XIcon (not a raw "×"), labelled "Close settings",
                            navigating to the board — the settings page's SOLE
                            exit (the "← Board" button is removed). */}
                        <button
                            type="button"
                            onClick={() => router.visit('/')}
                            aria-label="Close settings"
                            title="Close settings"
                            data-testid="settings-close"
                            className="inline-flex h-7 w-7 items-center justify-center rounded text-zinc-500 hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
                        >
                            <XIcon />
                        </button>
                    </div>
                </header>

                <main className="mx-auto w-full max-w-5xl flex-1 px-6 py-8">
                    <div className="flex flex-col gap-6 md:flex-row">
                        <div className="md:w-56 md:shrink-0">
                            <input
                                type="search"
                                value={filter}
                                onChange={(event) => setFilter(event.target.value)}
                                data-testid="settings-filter"
                                aria-label="Filter settings"
                                placeholder="Filter settings…"
                                className="mb-3 w-full rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                            />
                            <nav aria-label="Settings sections" className="flex flex-col gap-1">
                                {visibleSections.map((section) => {
                                    const isActive = active === section.name;
                                    return (
                                        <button
                                            key={section.name}
                                            type="button"
                                            data-testid={`settings-nav-${slug(section.name)}`}
                                            aria-current={isActive ? 'true' : undefined}
                                            onClick={() => selectSection(section.name)}
                                            className={`rounded px-3 py-1.5 text-left text-sm focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-500 ${
                                                isActive
                                                    ? 'bg-zinc-900 font-medium text-white dark:bg-zinc-100 dark:text-zinc-900'
                                                    : 'text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800'
                                            }`}
                                        >
                                            {section.name}
                                        </button>
                                    );
                                })}
                            </nav>
                        </div>

                        {activeIsPrompts ? (
                            <StagePromptsPane
                                prompts={promptsRows}
                                filtering={filtering}
                                filter={filter.trim()}
                                drafts={promptDrafts}
                                modelDrafts={modelDrafts}
                                discovery={discovery}
                                onDraftChange={setPromptDraft}
                                onModelDraftChange={setModelDraft}
                            />
                        ) : (
                            activeGroup && (
                                <section
                                    data-testid={`settings-pane-${slug(activeGroup.name)}`}
                                    className="min-w-0 flex-1"
                                >
                                    <h2 className="text-base font-semibold">{activeGroup.name}</h2>
                                    {activeGroup.description !== null && (
                                        <p
                                            data-testid="settings-pane-description"
                                            className="mt-1 text-sm text-zinc-500 dark:text-zinc-400"
                                        >
                                            {activeGroup.description}
                                        </p>
                                    )}

                                    {paneItems.length === 0 ? (
                                        <p
                                            data-testid="settings-no-matches"
                                            className="mt-4 text-sm text-zinc-500 dark:text-zinc-400"
                                        >
                                            No settings in this section match “{filter.trim()}”.
                                        </p>
                                    ) : (
                                        <ul className="mt-4 rounded-lg border border-zinc-200 bg-white px-4 dark:border-zinc-800 dark:bg-zinc-900">
                                            {paneItems.map((setting) => (
                                                <SettingDraft
                                                    key={setting.key}
                                                    setting={setting}
                                                    poolNames={poolNames}
                                                    discovery={discovery}
                                                    draft={draftFor(setting)}
                                                    onDraftChange={setDraft}
                                                    filtering={filtering}
                                                />
                                            ))}
                                        </ul>
                                    )}

                                    {/* The agent registry (add-agent-registry): the
                                    group's rows with inline add/edit/disable
                                    through the CRUD parity endpoints — the same
                                    thin-client pattern (reload after every
                                    write), outside the draft footer (the
                                    registry has its own controls). Disabled
                                    entries stay listed (they are NOT in the
                                    pool, the rows say so). */}
                                    {activeGroup.name === 'Agents' && (
                                        <div className="mt-6">
                                            <h3 className="mb-2 text-xs font-semibold uppercase tracking-wide text-zinc-400 dark:text-zinc-500">
                                                Registry
                                            </h3>
                                            <ul
                                                data-testid="agents-list"
                                                className="rounded-lg border border-zinc-200 bg-white px-4 dark:border-zinc-800 dark:bg-zinc-900"
                                            >
                                                {agents.length === 0 ? (
                                                    <li className="py-3 text-sm text-zinc-500 dark:text-zinc-400">
                                                        No agents registered yet — a fresh database starts empty; add
                                                        the first one below.
                                                    </li>
                                                ) : (
                                                    agents.map((agent) => <AgentRow key={agent.name} agent={agent} />)
                                                )}
                                            </ul>
                                            <AddAgentForm />
                                        </div>
                                    )}

                                    {/* The config-cache flush (add-file-driven-config
                                    D3/D8): kanbyte.env parses ONCE into the
                                    process cache; every save writes through, but
                                    a HAND EDIT only reaches the running app
                                    through this flush (no file watcher). The
                                    report shows what loaded + any warnings. */}
                                    {activeGroup.name === 'Developer' && (
                                        <div className="mt-6" data-testid="settings-flush-block">
                                            <h3 className="mb-2 text-xs font-semibold uppercase tracking-wide text-zinc-400 dark:text-zinc-500">
                                                Config cache
                                            </h3>
                                            <p className="mb-2 text-sm text-zinc-500 dark:text-zinc-400">
                                                kanbyte.env is read once into the process cache — saves write through,
                                                but a hand edit needs a flush to reach the running app (no file
                                                watcher).
                                            </p>
                                            <button
                                                type="button"
                                                onClick={() => void flushCache()}
                                                disabled={flushing}
                                                data-testid="settings-flush-cache"
                                                className="rounded bg-zinc-900 px-3 py-1.5 text-sm font-medium text-white hover:bg-zinc-700 disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                                            >
                                                {flushing ? 'Flushing…' : 'Flush config cache'}
                                            </button>
                                            {flushReport !== null && (
                                                <p
                                                    data-testid="settings-flush-report"
                                                    className="mt-2 text-sm text-zinc-600 dark:text-zinc-300"
                                                >
                                                    {flushReport}
                                                </p>
                                            )}
                                        </div>
                                    )}
                                </section>
                            )
                        )}
                    </div>

                    <p className="mt-8 text-xs text-zinc-500 dark:text-zinc-400">
                        Every item takes effect live — consumers read settings per use, so an override applies on the
                        next use without a restart. Deployment-level values (bind address, ports, app URL/key, database
                        paths) stay environment-owned per DEPLOYMENT.md. The Agents group manages the agent registry
                        (inline add/edit/disable through the parity endpoints); <code>agent.default_assigned</code>{' '}
                        picks the default agent for new assignments — the pin tier between the ticket's assigned agent
                        and the global <code>opencode_model</code>.
                    </p>
                </main>

                {/* The sticky action bar (refine-settings-ux-and-prompt-
                    variables item 5): ONE Save + Cancel, ALWAYS visible
                    (sticky bottom — in the viewport regardless of scroll) on
                    EVERY section; it REPLACES the per-pane footer. Section-
                    aware: the registry panes commit their changed drafts (one
                    PUT /api/settings/{key} per changed item — one
                    config_changed per key); the Prompts pane commits
                    its changed stages (one PUT /api/prompts/{stage} per
                    changed stage — content + model, no config_changed). Cancel discards the
                    active section's drafts (no requests). The testids are the
                    footer's (settings-save / settings-cancel — preserved). */}
                <div
                    data-testid="settings-action-bar"
                    className="sticky bottom-0 z-10 flex items-center justify-end gap-2 border-t border-zinc-200 bg-white/95 px-6 py-3 backdrop-blur dark:border-zinc-800 dark:bg-zinc-900/95"
                >
                    <button
                        type="button"
                        onClick={cancelSection}
                        disabled={saving}
                        data-testid="settings-cancel"
                        className="rounded px-3 py-1.5 text-sm text-zinc-600 hover:bg-zinc-100 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-500 disabled:opacity-50 dark:text-zinc-300 dark:hover:bg-zinc-800"
                    >
                        Cancel
                    </button>
                    <button
                        type="button"
                        onClick={() => void saveSection()}
                        disabled={saving || !hasChanges}
                        data-testid="settings-save"
                        className="rounded bg-zinc-900 px-3 py-1.5 text-sm font-medium text-white hover:bg-zinc-700 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-500 disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                    >
                        {saving ? 'Saving…' : 'Save'}
                    </button>
                </div>
            </div>

            <ActionToasts />
        </>
    );
}
