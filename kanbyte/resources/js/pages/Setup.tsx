import { Head, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { performAction } from '../lib/boardActions';
import type { DiscoveredModel, ModelDiscovery } from '../types/settings';

// The first-start setup wizard (add-file-driven-config D6): rendered at /setup
// while kanbyte.env is MISSING (the first-start marker — the redirect
// middleware sends web requests here). SKIPPABLE — the board is never
// hard-gated; agent readiness stays owned by the live_spawn gate.
//
// The MIN SET (D6, rationale pinned in the copy below): project_dir (no
// docroot = spawn steering undefined), opencode_api_url (the built-in default
// is node-specific), opencode_model (via discovery — unset falls to the server
// default, which on nodes whose default points at an unreachable provider
// leaves spawned agents unable to think). Secrets (OPENCODE_PASSWORD,
// KANBYTE_SEED_TOKEN) are WARNED-ABOUT, never collected (D5 — env-only);
// live_spawn STAYS OFF (the cost gate is an explicit later opt-in).
//
// Thin client (decision 9): the writes ride the parity settings endpoints (one
// PUT /api/settings/{key} per changed key — the same audit), discovery rides
// GET /api/models (the password stays env-only server-side). The page carries
// no UI-only state beyond the step drafts.

interface Props {
    /** The existing values (prefills; null when unset). */
    project_dir: string | null;
    opencode_api_url: string;
    opencode_model: string | null;
    /** The header's callback endpoint — PREFILLED-NOT-COLLECTED (surfaced for
     *  review; the wizard never writes it). */
    kanbyte_api_base: string;
    /** The current cost-gate state — the wizard's note says it stays OFF
     *  (unless already on; the wizard never flips it). */
    live_spawn: boolean;
    /** The env-secret STATUS (D6 — warned about, never collected). */
    secrets: { opencode_password_set: boolean; kanbyte_seed_token_set: boolean };
}

/** The step-1 field validation (mirrors the registry rules — the server
 *  re-validates on save; this is the UX half): a non-empty ABSOLUTE path, an
 *  http(s) URL. */
function absolutePathError(value: string): string | null {
    const trimmed = value.trim();
    if (trimmed === '') {
        return 'Required — the directory all agent work defaults output to.';
    }
    if (!trimmed.startsWith('/')) {
        return 'Expected an absolute path (e.g. /home/you/project).';
    }
    return null;
}

function urlError(value: string): string | null {
    const trimmed = value.trim();
    if (trimmed === '') {
        return 'Required — the OpenCode server API URL.';
    }
    if (!/^https?:\/\//.test(trimmed)) {
        return 'Expected an http(s) URL (e.g. http://127.0.0.1:49374).';
    }
    return null;
}

/** The step-2 model choices: the discovered listing + the server's default
 *  (when readable and not already listed) — the same flexible shape the
 *  Settings page's picker maps. */
function modelOptions(discovery: ModelDiscovery | null): DiscoveredModel[] {
    if (discovery === null) {
        return [];
    }
    const fallback = discovery.default;
    const defaultModel: DiscoveredModel | null =
        fallback !== null && typeof fallback['providerID'] === 'string' && typeof fallback['modelID'] === 'string'
            ? {
                  providerID: fallback['providerID'],
                  modelID: fallback['modelID'],
                  name: typeof fallback['name'] === 'string' ? fallback['name'] : null,
              }
            : null;
    const listed = discovery.models;
    const known = (model: DiscoveredModel): boolean =>
        model.providerID === defaultModel?.providerID && model.modelID === defaultModel?.modelID;
    return defaultModel !== null && !listed.some(known) ? [...listed, defaultModel] : listed;
}

const modelPin = (model: DiscoveredModel): string => `${model.providerID}/${model.modelID}`;

export default function Setup({
    project_dir,
    opencode_api_url,
    opencode_model,
    kanbyte_api_base,
    live_spawn,
    secrets,
}: Props) {
    // The step drafts (client state; the server re-validates on save).
    const [step, setStep] = useState(1);
    const [dir, setDir] = useState(project_dir ?? '');
    const [apiUrl, setApiUrl] = useState(opencode_api_url);
    const [model, setModel] = useState(opencode_model ?? '');

    // Step 2's discovery (queried with the ENTERED dir + endpoint — not yet
    // saved): auto-fetched on entering the step; the graceful ladder means a
    // degraded answer leaves the picker empty and manual entry available.
    const [discovery, setDiscovery] = useState<ModelDiscovery | null>(null);
    const [discovering, setDiscovering] = useState(false);
    useEffect(() => {
        if (step !== 2) {
            return;
        }
        let cancelled = false;
        setDiscovering(true);
        const query = new URLSearchParams({ directory: dir.trim(), api_url: apiUrl.trim() });
        fetch(`/api/models?${query.toString()}`, { headers: { Accept: 'application/json' } })
            .then((response) => (response.ok ? response.json() : null))
            .then((body: ModelDiscovery | null) => {
                if (!cancelled && body !== null) {
                    setDiscovery(body);
                }
            })
            .catch(() => {
                // Network-level failure only: the picker stays empty, manual
                // entry stands (never a dead end).
            })
            .finally(() => {
                if (!cancelled) {
                    setDiscovering(false);
                }
            });
        return () => {
            cancelled = true;
        };
    }, [step]);

    const dirError = absolutePathError(dir);
    const urlErr = urlError(apiUrl);
    const options = modelOptions(discovery);

    // Complete: ONE PUT per min-set field through the parity endpoints (the
    // same audit the Settings page rides), then the board. The model is
    // OPTIONAL here (the graceful ladder — server down ⇒ unset stands, the
    // server default applies at spawn); the other two are the min set.
    const [saving, setSaving] = useState(false);
    const complete = async (): Promise<void> => {
        setSaving(true);
        const writes: [string, string][] = [
            ['project_dir', dir.trim()],
            ['opencode_api_url', apiUrl.trim()],
        ];
        if (model.trim() !== '') {
            writes.push(['opencode_model', model.trim()]);
        }
        let saved = true;
        for (const [key, value] of writes) {
            const ok = await performAction(
                `/api/settings/${key}`,
                { method: 'PUT', body: JSON.stringify({ value }) },
                `Could not save ${key} ({status}).`,
            );
            saved = saved && ok;
        }
        setSaving(false);
        if (saved) {
            router.visit('/');
        }
    };

    return (
        <>
            <Head title="KanByte Setup" />

            <div className="flex min-h-screen flex-col bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
                <header className="border-b border-zinc-200 bg-white px-6 py-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <h1 className="text-lg font-semibold">Welcome to KanByte</h1>
                    <p className="mt-1 text-sm text-zinc-500 dark:text-zinc-400">
                        First start — <code>kanbyte.env</code> is missing. This wizard collects the min config set;
                        every value lands in the file (the settings storage) and the board stays usable either way — you
                        can skip and configure later in Settings.
                    </p>
                </header>

                <main className="mx-auto w-full max-w-2xl flex-1 px-6 py-8">
                    {/* The step indicator (client state; no server round-trips
                        between steps — discovery is the only step-2 call). */}
                    <ol
                        data-testid="setup-steps"
                        className="mb-6 flex items-center gap-2 text-xs text-zinc-500 dark:text-zinc-400"
                    >
                        {['Connection', 'Model', 'Review'].map((label, index) => (
                            <li
                                key={label}
                                data-testid={`setup-step-${index + 1}`}
                                data-active={step === index + 1 ? 'true' : undefined}
                                className={`rounded px-2 py-1 ${
                                    step === index + 1
                                        ? 'bg-zinc-900 font-medium text-white dark:bg-zinc-100 dark:text-zinc-900'
                                        : ''
                                }`}
                            >
                                {index + 1}. {label}
                            </li>
                        ))}
                    </ol>

                    <div className="rounded-lg border border-zinc-200 bg-white px-6 py-5 dark:border-zinc-800 dark:bg-zinc-900">
                        {step === 1 && (
                            <div data-testid="setup-panel-connection" className="flex flex-col gap-4">
                                <div>
                                    <label htmlFor="setup-project-dir" className="block text-sm font-medium">
                                        Project directory
                                    </label>
                                    <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
                                        The directory all agent work defaults output to — the project docroot. Without
                                        it, spawn steering is undefined.
                                    </p>
                                    <input
                                        id="setup-project-dir"
                                        type="text"
                                        value={dir}
                                        onChange={(event) => setDir(event.target.value)}
                                        data-testid="setup-project-dir"
                                        placeholder="/home/you/project"
                                        className="mt-2 w-full rounded border border-zinc-300 bg-white px-2 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                                    />
                                    {dirError !== null && (
                                        <p
                                            data-testid="setup-project-dir-error"
                                            className="mt-1 text-xs text-red-600 dark:text-red-400"
                                        >
                                            {dirError}
                                        </p>
                                    )}
                                </div>
                                <div>
                                    <label htmlFor="setup-api-url" className="block text-sm font-medium">
                                        OpenCode endpoint
                                    </label>
                                    <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
                                        The OpenCode server's API URL. The built-in default (http://127.0.0.1:4096) is
                                        node-specific — without the real endpoint, message delivery and spawn fail.
                                    </p>
                                    <input
                                        id="setup-api-url"
                                        type="text"
                                        value={apiUrl}
                                        onChange={(event) => setApiUrl(event.target.value)}
                                        data-testid="setup-api-url"
                                        placeholder="http://127.0.0.1:49374"
                                        className="mt-2 w-full rounded border border-zinc-300 bg-white px-2 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                                    />
                                    {urlErr !== null && (
                                        <p
                                            data-testid="setup-api-url-error"
                                            className="mt-1 text-xs text-red-600 dark:text-red-400"
                                        >
                                            {urlErr}
                                        </p>
                                    )}
                                </div>
                                <div className="flex justify-end">
                                    <button
                                        type="button"
                                        onClick={() => setStep(2)}
                                        disabled={dirError !== null || urlErr !== null}
                                        data-testid="setup-continue"
                                        className="rounded bg-zinc-900 px-4 py-1.5 text-sm font-medium text-white hover:bg-zinc-700 disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                                    >
                                        Continue
                                    </button>
                                </div>
                            </div>
                        )}

                        {step === 2 && (
                            <div data-testid="setup-panel-model" className="flex flex-col gap-4">
                                <div>
                                    <h2 className="text-sm font-medium">Pick a model</h2>
                                    <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
                                        Discovered from the OpenCode server for the entered directory. Unset falls to
                                        the server default — on nodes whose default points at an unreachable provider,
                                        spawned agents can't think; make the choice explicitly. You can also type
                                        providerID/modelID manually.
                                    </p>
                                </div>

                                {discovery?.warning != null && (
                                    <p
                                        data-testid="setup-model-warning"
                                        className="rounded bg-amber-50 px-3 py-2 text-xs text-amber-800 dark:bg-amber-950/40 dark:text-amber-200"
                                    >
                                        {discovery.warning} Manual entry stays available below.
                                    </p>
                                )}

                                <div className="flex flex-col gap-2">
                                    <select
                                        value={options.some((option) => modelPin(option) === model) ? model : ''}
                                        onChange={(event) => setModel(event.target.value)}
                                        data-testid="setup-model-picker"
                                        aria-label="Discovered models"
                                        className="rounded border border-zinc-300 bg-white px-2 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                                    >
                                        <option value="">
                                            {discovering ? 'Discovering…' : 'Pick a discovered model…'}
                                        </option>
                                        {options.map((option) => (
                                            <option key={modelPin(option)} value={modelPin(option)}>
                                                {option.name !== null
                                                    ? `${option.name} (${modelPin(option)})`
                                                    : modelPin(option)}
                                            </option>
                                        ))}
                                    </select>
                                    <input
                                        type="text"
                                        value={model}
                                        onChange={(event) => setModel(event.target.value)}
                                        data-testid="setup-model-manual"
                                        aria-label="Model pin (manual entry)"
                                        placeholder="providerID/modelID (manual)"
                                        className="rounded border border-zinc-300 bg-white px-2 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-900"
                                    />
                                    <p className="text-xs text-zinc-500 dark:text-zinc-400">
                                        Leave empty to use the server default at spawn time (onboarding can still
                                        complete — never a dead end).
                                    </p>
                                </div>

                                <div className="flex justify-between">
                                    <button
                                        type="button"
                                        onClick={() => setStep(1)}
                                        data-testid="setup-back"
                                        className="rounded px-3 py-1.5 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
                                    >
                                        Back
                                    </button>
                                    <button
                                        type="button"
                                        onClick={() => setStep(3)}
                                        data-testid="setup-continue"
                                        className="rounded bg-zinc-900 px-4 py-1.5 text-sm font-medium text-white hover:bg-zinc-700 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                                    >
                                        Continue
                                    </button>
                                </div>
                            </div>
                        )}

                        {step === 3 && (
                            <div data-testid="setup-panel-review" className="flex flex-col gap-4">
                                <h2 className="text-sm font-medium">Review & finish</h2>

                                {/* The min set (D6) — what the wizard collected. */}
                                <dl className="flex flex-col gap-1 text-sm" data-testid="setup-review-min-set">
                                    <div className="flex gap-2">
                                        <dt className="w-40 shrink-0 text-zinc-500 dark:text-zinc-400">
                                            Project directory
                                        </dt>
                                        <dd className="font-mono text-xs">{dir.trim()}</dd>
                                    </div>
                                    <div className="flex gap-2">
                                        <dt className="w-40 shrink-0 text-zinc-500 dark:text-zinc-400">
                                            OpenCode endpoint
                                        </dt>
                                        <dd className="font-mono text-xs">{apiUrl.trim()}</dd>
                                    </div>
                                    <div className="flex gap-2">
                                        <dt className="w-40 shrink-0 text-zinc-500 dark:text-zinc-400">Model</dt>
                                        <dd className="font-mono text-xs">
                                            {model.trim() !== ''
                                                ? model.trim()
                                                : 'unset — the server default applies at spawn'}
                                        </dd>
                                    </div>
                                    <div className="flex gap-2">
                                        <dt className="w-40 shrink-0 text-zinc-500 dark:text-zinc-400">API base</dt>
                                        <dd className="font-mono text-xs" title="Prefilled — not collected">
                                            {kanbyte_api_base}{' '}
                                            <span className="text-zinc-400">(prefilled — not collected)</span>
                                        </dd>
                                    </div>
                                </dl>

                                {/* The env-secret warnings (D6 — warned about,
                                    never collected; D5: env-only). */}
                                {(!secrets.opencode_password_set || !secrets.kanbyte_seed_token_set) && (
                                    <div
                                        data-testid="setup-secret-warnings"
                                        className="rounded bg-amber-50 px-3 py-2 text-xs text-amber-800 dark:bg-amber-950/40 dark:text-amber-200"
                                    >
                                        {!secrets.opencode_password_set && (
                                            <p>
                                                OPENCODE_PASSWORD is unset — spawn auth fails closed (the OpenCode
                                                server rejects unauthenticated calls). Set it in the environment.
                                            </p>
                                        )}
                                        {!secrets.kanbyte_seed_token_set && (
                                            <p>
                                                KANBYTE_SEED_TOKEN is unset — spawned agents can't authenticate with the
                                                KanByte API. Set it in the environment.
                                            </p>
                                        )}
                                        <p className="mt-1 text-amber-700 dark:text-amber-300">
                                            Secrets are env-only — the wizard never collects them into kanbyte.env.
                                        </p>
                                    </div>
                                )}

                                {/* The cost-gate note (D6 — live_spawn stays
                                    OFF; the wizard never flips it). */}
                                <p
                                    data-testid="setup-live-spawn-note"
                                    className="text-xs text-zinc-500 dark:text-zinc-400"
                                >
                                    {live_spawn
                                        ? 'Live spawn is currently ON (Settings → Developer) — this wizard does not change it.'
                                        : 'Live spawn stays OFF — the cost gate is an explicit later opt-in (Settings → Developer). Writing a brief and the board work fine without it; agent readiness is owned by that gate.'}
                                </p>

                                <div className="flex justify-between">
                                    <button
                                        type="button"
                                        onClick={() => setStep(2)}
                                        data-testid="setup-back"
                                        className="rounded px-3 py-1.5 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
                                    >
                                        Back
                                    </button>
                                    <button
                                        type="button"
                                        onClick={() => void complete()}
                                        disabled={saving}
                                        data-testid="setup-complete"
                                        className="rounded bg-zinc-900 px-4 py-1.5 text-sm font-medium text-white hover:bg-zinc-700 disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                                    >
                                        {saving ? 'Saving…' : 'Complete setup'}
                                    </button>
                                </div>
                            </div>
                        )}
                    </div>

                    {/* The skip acknowledgment (D6 — skippable; the board is
                        never hard-gated): /setup/skip writes the empty
                        kanbyte.env and lands on the board. */}
                    <div className="mt-4 flex justify-center">
                        <button
                            type="button"
                            onClick={() => router.visit('/setup/skip')}
                            data-testid="setup-skip"
                            className="text-sm text-zinc-500 underline hover:text-zinc-700 dark:text-zinc-400 dark:hover:text-zinc-200"
                        >
                            Skip setup for now
                        </button>
                    </div>
                </main>
            </div>
        </>
    );
}
