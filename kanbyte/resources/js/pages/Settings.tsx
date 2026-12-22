import { Head, router } from '@inertiajs/react';
import { useState } from 'react';

import { ActionToasts } from '../components/board/ActionToasts';
import { performAction } from '../lib/boardActions';
import type { AgentRegistryEntry } from '../types/board';
import type { SettingResource } from '../types/settings';

// The Settings page (add-settings-page task 6.1; board-ui): every registry
// item in its group, showing the effective value, its source (db / env /
// default), the validation rules, and how it takes effect — with inline
// edits through the PARITY endpoints (PUT/DELETE /api/settings/{key}), the
// same door agents use (design decision 9 — no human-only path).
//
// The Agents group went live with add-agent-registry: the registry rows
// (name, role, model, icon, enabled) with inline add/edit/disable through the
// CRUD parity endpoints (`GET`/`POST /api/agents`, `PATCH`/`DELETE
// /api/agents/{name}`) — the same thin-client pattern as the rest of the
// page (server-resolved props, reload after writes, shared toast channel) —
// and `agent.default_assigned` (a registry name or unset, validated against
// the enabled pool on save) joins the group's settings items.
//
// Thin client (decision 9): the list is the server-resolved prop (identical
// shape to GET /api/settings); a successful edit reloads the page so the
// server stays the source of truth (the board's reload pattern). Failures
// surface through the shared action-toast channel (lib/boardActions).
//
// Secret items (D5) are listed valueless with an "edit via environment"
// note — the value is never served, so there is nothing to mask.

interface Props {
    settings: SettingResource[];
    /** The agent registry (add-agent-registry; single fetch): the Agents
     * group's rows + the `agent.default_assigned` choice's enabled-pool
     * options. */
    agents: AgentRegistryEntry[];
}

/** The source badge's look — db (an override exists) reads as the active
 *  tier; env/default are the fallbacks. */
const SOURCE_STYLES: Record<SettingResource['source'], string> = {
    db: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-900 dark:text-emerald-200',
    env: 'bg-zinc-100 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300',
    default: 'bg-zinc-100 text-zinc-500 dark:bg-zinc-800 dark:text-zinc-400',
};

function formatValue(setting: SettingResource): string {
    if (setting.value === null) {
        return 'unset';
    }
    return String(setting.value);
}

/** One settings row: the item's metadata + the inline edit controls.
 *  `poolNames` is the enabled agent registry names — the choice options of
 *  the `agent.default_assigned` key (add-agent-registry; every other choice
 *  key keeps its fixed vocabulary). */
function SettingRow({ setting, poolNames }: { setting: SettingResource; poolNames: string[] }) {
    const [editing, setEditing] = useState(false);
    const [draft, setDraft] = useState(formatValue(setting));

    const selectOptions =
        setting.type === 'boolean'
            ? ['true', 'false']
            : setting.key === 'agent.default_assigned'
              ? poolNames
              : setting.type === 'choice'
                ? ['light', 'dark']
                : null;

    const save = async () => {
        const saved = await performAction(
            `/api/settings/${setting.key}`,
            { method: 'PUT', body: JSON.stringify({ value: draft }) },
            `Could not save ${setting.key} ({status}).`,
        );
        if (saved) {
            setEditing(false);
            // The server stays the source of truth: reload re-resolves every
            // item (the page prop carries the new effective value + source).
            router.reload();
        }
    };

    const clear = async () => {
        const cleared = await performAction(
            `/api/settings/${setting.key}`,
            { method: 'DELETE' },
            `Could not reset ${setting.key} ({status}).`,
        );
        if (cleared) {
            setEditing(false);
            router.reload();
        }
    };

    return (
        <li
            data-testid={`settings-row-${setting.key}`}
            className="flex flex-col gap-2 border-b border-zinc-100 py-3 last:border-b-0 dark:border-zinc-800"
        >
            <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium">{setting.label}</span>
                <code className="text-xs text-zinc-500 dark:text-zinc-400">{setting.key}</code>
                <span
                    className={`rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide ${SOURCE_STYLES[setting.source]}`}
                    title={`This value comes from the ${setting.source} tier (db override → env → default)`}
                >
                    {setting.source}
                </span>
                {setting.secret && (
                    <span className="rounded bg-amber-100 px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-amber-800 dark:bg-amber-900 dark:text-amber-200">
                        secret
                    </span>
                )}
                <span className="ml-auto text-xs text-zinc-500 dark:text-zinc-400" title="How the item takes effect">
                    {setting.takes_effect}
                </span>
            </div>

            {setting.secret ? (
                // D5: secrets are env-only — listed, valueless, not editable.
                <p className="text-sm text-zinc-500 dark:text-zinc-400">
                    Set via environment; not editable here. {setting.validation}.
                </p>
            ) : editing ? (
                <div className="flex flex-wrap items-center gap-2">
                    {selectOptions ? (
                        <select
                            value={draft}
                            onChange={(event) => setDraft(event.target.value)}
                            className="rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                            aria-label={`${setting.label} value`}
                        >
                            {selectOptions.map((option) => (
                                <option key={option} value={option}>
                                    {option}
                                </option>
                            ))}
                        </select>
                    ) : (
                        <input
                            type="text"
                            value={draft}
                            onChange={(event) => setDraft(event.target.value)}
                            className="w-64 rounded border border-zinc-300 bg-white px-2 py-1 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                            aria-label={`${setting.label} value`}
                        />
                    )}
                    <button
                        type="button"
                        onClick={save}
                        data-testid={`settings-save-${setting.key}`}
                        className="rounded bg-zinc-900 px-3 py-1 text-sm font-medium text-white hover:bg-zinc-700 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                    >
                        Save
                    </button>
                    <button
                        type="button"
                        onClick={() => {
                            setDraft(formatValue(setting));
                            setEditing(false);
                        }}
                        className="rounded px-3 py-1 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
                    >
                        Cancel
                    </button>
                    {setting.source === 'db' && (
                        <button
                            type="button"
                            onClick={clear}
                            data-testid={`settings-clear-${setting.key}`}
                            className="rounded px-3 py-1 text-sm text-red-600 hover:bg-red-50 dark:text-red-400 dark:hover:bg-red-950"
                            title="Clear the db override — the value falls back to env/default"
                        >
                            Clear override
                        </button>
                    )}
                </div>
            ) : (
                <div className="flex flex-wrap items-center gap-2">
                    <code className="text-sm">{formatValue(setting)}</code>
                    <button
                        type="button"
                        onClick={() => {
                            setDraft(formatValue(setting));
                            setEditing(true);
                        }}
                        data-testid={`settings-edit-${setting.key}`}
                        className="rounded px-2 py-0.5 text-xs font-medium text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
                        aria-label={`Edit ${setting.label}`}
                    >
                        Edit
                    </button>
                </div>
            )}

            <p className="text-xs text-zinc-500 dark:text-zinc-400">
                {setting.validation}
                {setting.env_default !== null && (
                    <span className="text-zinc-400 dark:text-zinc-500">
                        {' '}
                        · built-in default: {String(setting.env_default)}
                    </span>
                )}
            </p>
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

export default function Settings({ settings, agents }: Props) {
    // Group in registry order (the server's order — data-driven from the
    // registry; new groups are additive, add-settings-page D6).
    const groups: { name: string; items: SettingResource[] }[] = [];
    for (const setting of settings) {
        const group = groups.find((entry) => entry.name === setting.group);
        if (group) {
            group.items.push(setting);
        } else {
            groups.push({ name: setting.group, items: [setting] });
        }
    }

    // The enabled pool — the `agent.default_assigned` choice's options (the
    // save validates against it server-side; a stale pick refuses 422 and
    // toasts the pool as the reason).
    const poolNames = agents.filter((entry) => entry.enabled).map((entry) => entry.name);

    return (
        <>
            <Head title="KanByte Settings" />

            <div className="flex min-h-screen flex-col bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
                <header className="flex items-center gap-4 border-b border-zinc-200 bg-white px-6 py-3 dark:border-zinc-800 dark:bg-zinc-900">
                    <button
                        type="button"
                        onClick={() => router.visit('/')}
                        className="rounded px-2 py-1 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
                        aria-label="Back to the board"
                    >
                        ← Board
                    </button>
                    <h1 className="text-lg font-semibold">Settings</h1>
                    <span className="text-xs text-zinc-500 dark:text-zinc-400">
                        Effective value · source · validation · take-effect — edits write through the parity API
                    </span>
                </header>

                <main className="mx-auto w-full max-w-3xl flex-1 px-6 py-8">
                    {groups.map((group) => (
                        <section key={group.name} className="mb-8">
                            <h2 className="mb-2 text-sm font-semibold uppercase tracking-wide text-zinc-500 dark:text-zinc-400">
                                {group.name}
                            </h2>
                            <ul className="rounded-lg border border-zinc-200 bg-white px-4 dark:border-zinc-800 dark:bg-zinc-900">
                                {group.items.map((setting) => (
                                    <SettingRow key={setting.key} setting={setting} poolNames={poolNames} />
                                ))}
                            </ul>

                            {/* The agent registry (add-agent-registry): the
                                group's rows with inline add/edit/disable
                                through the CRUD parity endpoints — the same
                                thin-client pattern (reload after every write).
                                Disabled entries stay listed (they are NOT in
                                the pool, the rows say so). */}
                            {group.name === 'Agents' && (
                                <div className="mt-3">
                                    <h3 className="mb-2 text-xs font-semibold uppercase tracking-wide text-zinc-400 dark:text-zinc-500">
                                        Registry
                                    </h3>
                                    <ul
                                        data-testid="agents-list"
                                        className="rounded-lg border border-zinc-200 bg-white px-4 dark:border-zinc-800 dark:bg-zinc-900"
                                    >
                                        {agents.length === 0 ? (
                                            <li className="py-3 text-sm text-zinc-500 dark:text-zinc-400">
                                                No agents registered yet — a fresh database starts empty; add the first
                                                one below.
                                            </li>
                                        ) : (
                                            agents.map((agent) => <AgentRow key={agent.name} agent={agent} />)
                                        )}
                                    </ul>
                                    <AddAgentForm />
                                </div>
                            )}
                        </section>
                    ))}

                    <p className="text-xs text-zinc-500 dark:text-zinc-400">
                        Every item takes effect live — consumers read settings per use, so an override applies on the
                        next use without a restart. Deployment-level values (bind address, ports, app URL/key, database
                        paths) stay environment-owned per DEPLOYMENT.md. The Agents group manages the agent registry
                        (inline add/edit/disable through the parity endpoints); <code>agent.default_assigned</code>{' '}
                        picks the default agent for new assignments — the pin tier between the ticket's assigned agent
                        and the global <code>opencode_model</code>.
                    </p>
                </main>
            </div>

            <ActionToasts />
        </>
    );
}
