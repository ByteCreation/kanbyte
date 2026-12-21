import { Head, router } from '@inertiajs/react';
import { useState } from 'react';

import { ActionToasts } from '../components/board/ActionToasts';
import { performAction } from '../lib/boardActions';
import type { SettingResource } from '../types/settings';

// The Settings page (add-settings-page task 6.1; board-ui): every registry
// item in its group, showing the effective value, its source (db / env /
// default), the validation rules, and how it takes effect — with inline
// edits through the PARITY endpoints (PUT/DELETE /api/settings/{key}), the
// same door agents use (design decision 9 — no human-only path).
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

/** One settings row: the item's metadata + the inline edit controls. */
function SettingRow({ setting }: { setting: SettingResource }) {
    const [editing, setEditing] = useState(false);
    const [draft, setDraft] = useState(formatValue(setting));

    const selectOptions =
        setting.type === 'boolean' ? ['true', 'false'] : setting.type === 'choice' ? ['light', 'dark'] : null;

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

export default function Settings({ settings }: Props) {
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
                                    <SettingRow key={setting.key} setting={setting} />
                                ))}
                            </ul>
                        </section>
                    ))}

                    <p className="text-xs text-zinc-500 dark:text-zinc-400">
                        Every item takes effect live — consumers read settings per use, so an override applies on the
                        next use without a restart. Deployment-level values (bind address, ports, app URL/key, database
                        paths) stay environment-owned per DEPLOYMENT.md. The Agents group is reserved for a future
                        change (the <code>agent.*</code> namespace).
                    </p>
                </main>
            </div>

            <ActionToasts />
        </>
    );
}
