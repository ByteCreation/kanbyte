import { Head, router } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState } from 'react';

import { ActionToasts } from '../components/board/ActionToasts';
import { DirectoryPickerButton } from '../components/board/DirectoryPickerButton';
import { MoonIcon, RefreshIcon, SunIcon, XIcon } from '../components/board/icons';
import { Badge } from '../components/ui/Badge';
import { BrandMarkNav } from '../components/ui/BrandLogo';
import { Button } from '../components/ui/Button';
import { FOCUS_RING } from '../components/ui/Button';
import { Card } from '../components/ui/Card';
import { ConfirmPopup } from '../components/ui/ConfirmPopup';
import { SelectInput } from '../components/ui/SelectInput';
import { Switch } from '../components/ui/Switch';
import { TextArea } from '../components/ui/TextArea';
import { TextInput } from '../components/ui/TextInput';
import { performAction, performActionDetailed, reportActionError } from '../lib/boardActions';
import type { PrerequisiteRef } from '../lib/boardActions';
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
// Editing is IMMEDIATE/DEBOUNCED auto-save (refine-settings-ux-and-prompt-
// variables §9 — the save-behaviour unification, owner directive 2026-12-29;
// the sticky Save/Cancel bar of item 5 is REMOVED): selects, toggles, and the
// Appearance theme select fire ONE `PUT /api/settings/{key}` ON CHANGE (one
// `config_changed` event per changed key — the audit stays per-key); text
// inputs DEBOUNCE (~1s idle) into one PUT per field (the unsaved text IS a
// draft until its debounce fires); the Prompts pane saves the same way (the
// content editor debounced, the model selector immediate — ONE
// `PUT /api/prompts/{stage}` per changed stage carrying {content, model}, no
// event). Every field reports its outcome through a PER-FIELD green/red
// indicator (§9.3 — green = saved, red = failed carrying the API's message;
// a failed save keeps the field's value for correction); the row reflects its
// saved value IN PLACE (no full-page reload per change — the source badge
// flips client-side on success; the server stays truth via the config store).
// Clear override stays a DELETE (a distinct operation from editing; shown only
// while source=file — it removes the kanbyte.env entry), gated behind the
// destructive-act confirmation (item 2) and reported through the same
// per-field channel; Restore default likewise (both keep their reload — the
// resolution re-resolves).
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
// URL reflection) stays client state; saves never touch it (field saves do
// NOT reload the page at all under auto-save — §9; Clear/Restore keep their
// reload, which preserves the URL).
//
// Kept from the single-list page (add-settings-page): effective value +
// source badge (file/env/default — add-file-driven-config D4: the db tier
// retired, secrets stay env-only valueless) + validation + take-effect per
// item; secrets (D5) listed valueless with the "edit via environment" note;
// the Kanbyte brand top-left with the close-x as the SOLE exit (item 3 — the
// "← Board" button is removed); the theme row in Appearance (server-backed —
// the head script is untouched). The parity surface is unchanged: the same
// three endpoints (plus the two add-file-driven-config additions: the model
// discovery proxy + the flush-cache endpoint).
//
// Thin client (decision 9): the list is the server-resolved prop (identical
// shape to GET /api/settings); the server stays the source of truth via the
// config store — a successful FIELD save reflects in place (the row's value +
// source badge update client-side; no reload per change, §9), while Clear
// override + Restore default keep the reload (their resolution re-resolves).
// Failures surface through the shared action-toast channel (lib/boardActions)
// AND the per-field indicator.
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

/** The source badge's Badge tone — file (a kanbyte.env entry exists) reads as
 *  the active tier (success); env/default are the fallbacks (the env tier only
 *  remains for the valueless secret rows — add-file-driven-config D4). The
 *  Badge primitive owns the chip vocabulary (design-system D1). */
const SOURCE_TONES: Record<SettingResource['source'], 'success' | 'neutral' | 'muted'> = {
    file: 'success',
    env: 'neutral',
    default: 'muted',
};

/** The matched-row highlight (refine-settings-discoverability item 4 — D3):
 *  ONE shared treatment for the registry + Prompts rows — a highlight-
 *  coloured BORDER + a SOFT fill, so a filter match reads as prominently as
 *  the nav highlight. Token conformance (remediate-design-consistency-audit
 *  finding 3): the WARNING token family — `border-warning` (amber-400 in BOTH
 *  themes) + `bg-warning-soft` (amber-50 light / amber-950/40 dark) — the
 *  raw amber palette classes + the `dark:` pair are gone (the tokens flip per
 *  theme on their own). The `data-match` attribute is the e2e pin; the filter
 *  requirement pins EXISTENCE ("with the match highlighted"), not the
 *  treatment. */
const MATCH_HIGHLIGHT = 'border border-warning bg-warning-soft';

/** The per-field save outcome (§9.3; the lifecycle per §10 — the owner's
 *  cycle-2 directive): GREEN = saved, RED = failed carrying the API's
 *  message. The owner's rule: SUCCESS feedback fades out and auto-dismisses
 *  ~3s after landing (the `fading` flag drives the opacity transition; the
 *  page's timers unmount it); ERROR feedback is the EXCEPTION — it MUST
 *  STAY: no fade, no timer, NO clear-on-edit — it survives the field's
 *  correction edit until the field's NEXT save lands (a success replaces it
 *  with GREEN, which then fades; a further failure replaces it with the new
 *  API message, still persisting). This OVERRIDES the §9.3-era recorded
 *  decision ("persists until the field's next edit"); §9.3 stays untouched
 *  as the historical record. Keyed by setting key / `prompt:{stage}` in the
 *  page's status map. */
interface FieldStatus {
    state: 'saved' | 'failed';
    message?: string;
    /** §10: GREEN only — the fade stage before the ~3s unmount. */
    fading?: boolean;
    /** The structured config-prerequisite refusal (enforce-config-dependencies)
     *  — the unset prerequisite's {key, label, section}; SaveStatus renders
     *  the actionable link from it (the message + the link to the section
     *  where the prerequisite is set). Absent on every other outcome. */
    prerequisite?: PrerequisiteRef;
}

/** The debounce idle window for text inputs + the prompts' content editors
 *  (§9.1: "~1s idle" — the owner's figure; one PUT per field after typing
 *  stops, NOT per keystroke). */
const SAVE_DEBOUNCE_MS = 1000;

/** §10 (the owner's cycle-2 directive): GREEN "Saved" feedback fades out +
 *  auto-dismisses ~3s after landing, no user action. The fade stage starts
 *  ~400ms BEFORE dismissal so the indicator visibly fades rather than
 *  popping away. RED NEVER fades (no timer — it stays until the field's
 *  next save lands). */
const SAVE_FEEDBACK_FADE_MS = 2600;
const SAVE_FEEDBACK_MS = 3000;

/** The per-field save indicator (every config row + every stage-prompt row —
 *  §9.3): a scoped outcome on the row that TRIGGERED the save, NOT merely a
 *  global toast (the shared channel still carries failures — the indicator is
 *  the scoped half). GREEN "Saved" on success — fades out + auto-dismisses
 *  ~3s after landing (§10 — the `fading` stage); RED the API's message on
 *  failure (the field keeps its value for correction; RED STAYS — no fade,
 *  no timer, §10). `role="status"` — the outcome is announced as it lands. */
function SaveStatus({ status, testId }: { status: FieldStatus | undefined; testId: string }) {
    if (status === undefined) {
        return null;
    }
    const failed = status.state === 'failed';
    return (
        <span
            data-testid={testId}
            role="status"
            title={failed ? status.message : 'The field saved successfully'}
            className={`text-xs font-medium transition-opacity duration-300 ${
                failed ? 'text-danger-text' : 'text-success-text'
            } ${!failed && status.fading === true ? 'opacity-0' : 'opacity-100'}`}
        >
            {failed ? (status.message ?? 'Save failed') : 'Saved'}
            {failed && status.prerequisite !== undefined && (
                <>
                    {' '}
                    {/* The actionable link (enforce-config-dependencies): the
                        prerequisite's config location — the section deep link
                        `/settings?section={slug}`. A REAL anchor (full
                        navigation — the section param applies on mount; an
                        in-page Inertia visit would not re-run the section
                        init). */}
                    <a
                        href={`/settings?section=${slug(status.prerequisite.section)}`}
                        className="underline underline-offset-2 hover:opacity-80"
                    >
                        Set {status.prerequisite.label}
                    </a>
                </>
            )}
        </span>
    );
}

/** Whether a `GET /api/models` body carries at least one model name — the
 *  listing OR the readable server default (the D8 option construction's two
 *  rungs). The failure-surfacing trigger's truth (surface-model-retrieval-
 *  failures): "No models found" means NO dropdown option would render — an
 *  empty listing AND no readable default. */
function discoveryHasModelNames(body: ModelDiscovery | null): boolean {
    if (body === null) {
        return false;
    }
    if (body.models.length > 0) {
        return true;
    }
    const fallback = body.default;
    return fallback !== null && typeof fallback['providerID'] === 'string' && typeof fallback['modelID'] === 'string';
}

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

/** The select vocabulary for a choice item (null = free text): the theme is
 *  light/dark, the default-assigned choice lists the enabled pool
 *  (add-agent-registry; every other choice key keeps its fixed vocabulary).
 *  Booleans are NOT selects — they render the Switch primitive (D4). */
function selectOptionsFor(setting: SettingResource, poolNames: string[]): string[] | null {
    if (setting.key === 'agent.default_assigned') {
        return poolNames;
    }
    if (setting.type === 'choice') {
        return ['light', 'dark'];
    }
    return null;
}

/** One settings row (restructure-settings-rows D2): the item's NAME on the
 *  LEFT (label + key chip + source/secret badges as secondary metadata) with
 *  its editable control on the RIGHT (secret rows: NO control — line 3
 *  carries the env note), the visible description line beneath (D6), and the
 *  metadata line (validation · built-in default · take-effect). `poolNames`
 *  is the enabled agent registry names — the choice options of the
 *  `agent.default_assigned` key (add-agent-registry). Editing is auto-save
 *  (§9 — the save-behaviour unification): selects/toggles fire
 *  `onImmediateSave` ON CHANGE; text inputs fire `onDebouncedSave` (~1s
 *  idle); the per-field outcome lands in `status` (the green/red indicator);
 *  `sourceOverride` is the client-side badge flip on a successful save (the
 *  row reflects its saved value IN PLACE — no reload per change).
 *  `filtering` marks the row as a filter match (highlighted). */
function SettingDraft({
    setting,
    poolNames,
    discovery,
    modelError,
    modelsRetrying,
    onRetryModels,
    draft,
    status,
    sourceOverride,
    onImmediateSave,
    onDebouncedSave,
    onCleared,
    filtering,
}: {
    setting: SettingResource;
    poolNames: string[];
    /** The `GET /api/models` discovery (add-file-driven-config D8) — feeds the
     *  `opencode_model` row's discovered-models picker; null while the fetch
     *  is in flight or degraded (the manual entry stays available — never a
     *  dead end). */
    discovery: ModelDiscovery | null;
    /** The model-retrieval failure's {status-code} token
     *  (surface-model-retrieval-failures) — null while the retrieval stands
     *  good; drives the `opencode_model` row's refresh icon + amber error. */
    modelError: string | null;
    /** The retry in flight (the refresh icon disables while it runs). */
    modelsRetrying: boolean;
    /** The refresh icon's handler — re-runs the retrieval IN PLACE. */
    onRetryModels: () => void;
    draft: string;
    /** The per-field save outcome (§9.3) — undefined until the field's first
     *  save result. */
    status: FieldStatus | undefined;
    /** The client-side source flip on a successful save (§9 — in-place row):
     *  the badge reads `file` once the PUT landed, without a reload. */
    sourceOverride: SettingResource['source'] | undefined;
    /** Immediate controls (select/switch/picker): ONE PUT on change. */
    onImmediateSave: (key: string, value: string) => void;
    /** Text inputs: the ~1s-idle debounce (§9.1). */
    onDebouncedSave: (key: string, value: string) => void;
    /** The Clear override's outcome (the page drops the draft + the source
     *  flip and reports through the per-field channel). */
    onCleared: (key: string, ok: boolean, message: string | null) => void;
    filtering: boolean;
}) {
    const resolved = resolvedText(setting);
    // The badge's tier: the client-side flip once a save landed (§9 — the row
    // reflects its saved value in place; the server re-resolves on the next
    // full load).
    const effectiveSource = sourceOverride ?? setting.source;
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
    // the manual re-entry (no in-app undo). Dismissal fires NOTHING. The
    // outcome reports through the PER-FIELD channel (§9.3 — the page drops the
    // draft + the source flip on success and reloads; the row re-resolves).
    const [clearing, setClearing] = useState(false);
    const clear = async (): Promise<boolean> => {
        setClearing(true);
        const result = await performActionDetailed(
            `/api/settings/${setting.key}`,
            { method: 'DELETE' },
            `Could not reset ${setting.key} ({status}).`,
        );
        setClearing(false);
        onCleared(setting.key, result.ok, result.message);
        if (result.ok) {
            router.reload();
        }
        return result.ok;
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
            className={`flex flex-col gap-2 py-3 ${
                filtering ? MATCH_HIGHLIGHT : 'border-b border-zinc-100 last:border-b-0 dark:border-zinc-800'
            }`}
        >
            {/* Line 1 (restructure-settings-rows D2): the NAME left (label +
                key chip + badges) with the editable control RIGHT; secret
                rows carry NO control (line 3 carries the env note). */}
            <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium">{setting.label}</span>
                <code className="text-xs text-zinc-500 dark:text-zinc-400">{setting.key}</code>
                <Badge
                    tone={SOURCE_TONES[effectiveSource]}
                    title={`This value comes from the ${effectiveSource} tier (kanbyte.env → built-in default)`}
                >
                    {effectiveSource}
                </Badge>
                {setting.secret && <Badge tone="warning">secret</Badge>}
                {/* The amber essential note (enforce-config-dependencies Batch E
                    decision 16): an UNSET essential setting states it is
                    essential + has to be filled in (warning-token family — the
                    same amber as the "!" indicator + the secret badge); it
                    CLEARS once set; universal — future essential settings
                    inherit it (data-driven off the `essential` field).
                    Dark-mode correct (the warning-text token flips). */}
                {setting.essential && setting.value === null && (
                    <span
                        data-testid={`settings-essential-note-${setting.key}`}
                        className="text-xs font-medium text-warning-text"
                        title="This setting is essential — it has to be filled in before ticket creation and dependent saves can be used"
                    >
                        Essential — has to be filled in
                    </span>
                )}
                {!setting.secret && (
                    <span className="ml-auto flex flex-wrap items-center gap-2">
                        {/* The per-field save outcome (§9.3) — scoped to THIS
                            row, not merely the global toast. */}
                        <SaveStatus status={status} testId={`settings-save-status-${setting.key}`} />
                        {setting.type === 'boolean' ? (
                            // D4 (establish-design-system-and-ui-consistency):
                            // boolean settings render the Switch — never a
                            // true/false select. The draft STAYS the 'true'/
                            // 'false' string, so the save contract (PUT
                            // /api/settings/{key} with the string value) is
                            // unchanged (D8); the gate caution holds — the
                            // switch RENDERS state and nothing spawns. Under
                            // auto-save (§9) the change fires the PUT
                            // IMMEDIATELY (the wire is unchanged).
                            <Switch
                                checked={draft === 'true'}
                                onCheckedChange={(next) => onImmediateSave(setting.key, next ? 'true' : 'false')}
                                label={setting.label}
                                testId={`settings-boolean-${setting.key}`}
                            />
                        ) : optionValues !== null ? (
                            // Item 4: the closed select never exceeds the card —
                            // min-w-0 (the flex row's automatic minimum) + a
                            // max-w bound + truncation of the visible text; the
                            // open dropdown + the title keep the full option.
                            // The change fires the PUT IMMEDIATELY (§9 — no
                            // Save click; the theme select rides the shared
                            // optimistic lib/theme path via the page's
                            // dispatcher).
                            <SelectInput
                                value={draft}
                                onChange={(event) => onImmediateSave(setting.key, event.target.value)}
                                className="min-w-0 max-w-64 truncate"
                                aria-label={`${setting.label} value`}
                                title={draft === '' ? 'unset' : draft}
                            >
                                {optionValues.map((option) => (
                                    <option key={option} value={option} disabled={option === ''}>
                                        {option === '' ? 'unset' : option}
                                    </option>
                                ))}
                            </SelectInput>
                        ) : (
                            <>
                                <TextInput
                                    type="text"
                                    value={draft}
                                    onChange={(event) => onDebouncedSave(setting.key, event.target.value)}
                                    className="w-64"
                                    aria-label={`${setting.label} value`}
                                />
                                {/* The directory picker (enforce-config-dependencies
                                    Batch F): the project_dir row's folder-icon
                                    button (ADJACENT — the model-picker precedent;
                                    decision 21). The pick populates the input and
                                    the row's debounce save then carries it — the
                                    SAME contract as manual typing (populate, NOT
                                    auto-save by the picker itself). */}
                                {setting.key === 'project_dir' && (
                                    <DirectoryPickerButton
                                        onPicked={(path) => onDebouncedSave(setting.key, path)}
                                        messageTestId="settings-project-picker-message"
                                    />
                                )}
                            </>
                        )}
                        {/* The discovered-models picker (add-file-driven-config
                            D8): alongside manual entry — the pick writes the
                            value as `providerID/modelID` (the pin format the
                            registry validates) and saves IMMEDIATELY like any
                            select (§9). */}
                        {modelPickerOptions !== null && (
                            // Item 4: same constraint as the option-value
                            // select — a long discovered-model name must never
                            // push the closed control past the card (the
                            // screenshot's failure case); the open dropdown +
                            // the title carry the full option text.
                            <SelectInput
                                value={selectedModel !== undefined ? draft : ''}
                                onChange={(event) => {
                                    if (event.target.value !== '') {
                                        onImmediateSave(setting.key, event.target.value);
                                    }
                                }}
                                data-testid="settings-model-picker"
                                className="min-w-0 max-w-64 truncate"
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
                            </SelectInput>
                        )}
                        {/* The model-retrieval failure surfacing
                            (surface-model-retrieval-failures): the refresh icon
                            sits BESIDE the picker — or, on a hard failure where
                            the picker is hidden, beside the manual entry — and
                            re-runs the `GET /api/models` retrieval IN PLACE (no
                            page reload). The graceful fallbacks stay
                            (never a dead end): the manual entry remains during
                            the surfacing. */}
                        {setting.key === 'opencode_model' && modelError !== null && (
                            <Button
                                variant="ghost"
                                size="sm"
                                icon={<RefreshIcon />}
                                onClick={onRetryModels}
                                disabled={modelsRetrying}
                                aria-label="Refresh the discovered models"
                                title={modelsRetrying ? 'Refreshing the model list…' : 'Refresh the model list'}
                                data-testid="settings-model-refresh"
                            />
                        )}
                        {effectiveSource === 'file' && (
                            <ConfirmPopup
                                triggerTestId={`settings-clear-${setting.key}`}
                                triggerLabel="Clear override"
                                triggerTitle="Remove the kanbyte.env entry — the value falls back to the built-in default"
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

            {/* The amber model-retrieval error (surface-model-retrieval-
                failures): the warning-text token (NEVER a hardcoded colour —
                the Design system's amber = warning role) carries the owner's
                literal template; {status-code} is the retrieval's ACTUAL HTTP
                status ("network" when the fetch threw — no status exists).
                BENEATH the dropdown; the manual entry stays (never a dead
                end), and the passive settings-model-warning text coexists
                below (the recorded call). */}
            {setting.key === 'opencode_model' && modelError !== null && (
                <p data-testid="settings-model-error" className="text-xs text-warning-text">
                    Error: {modelError}. No models found. Refresh to try again.
                </p>
            )}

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
                ladder; Batch 2 decision 10 — the GENERAL copy for EVERY
                degradation mode, the owner's typo-corrected wording): the UI
                says so; manual entry stays available (never a dead end — the
                suffix carries the sign-post exactly once, decision 11). */}
            {setting.key === 'opencode_model' && discovery?.warning != null && (
                <p data-testid="settings-model-warning" className="text-xs text-warning-text">
                    {discovery.warning} Manual entry stays available — type providerID/modelID above.
                </p>
            )}
        </li>
    );
}

/** One agent registry row (add-agent-registry): name + role + the optional
 *  pin/icon + the pool flag, with inline edit (role/model/icon), the
 *  enable/disable toggle, and a confirmed remove (the unified ConfirmPopup —
 *  D3) — all through the CRUD parity endpoints, reload after every write (the
 *  thin-client pattern). */
function AgentRow({ agent }: { agent: AgentRegistryEntry }) {
    const [editing, setEditing] = useState(false);
    const [role, setRole] = useState(agent.role);
    const [model, setModel] = useState(agent.model ?? '');
    const [icon, setIcon] = useState(agent.icon ?? '');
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

    // Hard delete (DELETE /api/agents/{name}) — gated behind the unified
    // ConfirmPopup (D3: the inline two-step was the outlier; the owner's
    // "warning dialogs when clicked" — one dialog everywhere). True closes
    // the popup; false keeps it open (the toast already carries the reason).
    const remove = async (): Promise<boolean> => {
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
        return ok;
    };

    return (
        <li
            data-testid={`agents-row-${agent.name}`}
            className="flex flex-col gap-2 border-b border-zinc-100 py-3 last:border-b-0 dark:border-zinc-800"
        >
            <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium">{agent.name}</span>
                <span className="text-sm text-zinc-600 dark:text-zinc-300">{agent.role}</span>
                {!agent.enabled && <Badge tone="muted">disabled</Badge>}
                <span
                    className="ml-auto text-xs text-zinc-500 dark:text-zinc-400"
                    title="The optional model pin + icon"
                >
                    {agent.model ?? 'no pin'} · {agent.icon ?? 'no icon'}
                </span>
            </div>

            {editing ? (
                <div className="flex flex-wrap items-center gap-2">
                    <TextInput
                        type="text"
                        value={role}
                        onChange={(event) => setRole(event.target.value)}
                        placeholder="Role (required)"
                        aria-label={`Role of ${agent.name}`}
                        className="w-48"
                    />
                    <TextInput
                        type="text"
                        value={model}
                        onChange={(event) => setModel(event.target.value)}
                        placeholder="Model pin (providerID/modelID, empty clears)"
                        aria-label={`Model pin of ${agent.name}`}
                        className="w-64"
                    />
                    <TextInput
                        type="text"
                        value={icon}
                        onChange={(event) => setIcon(event.target.value)}
                        placeholder="Icon (glyph key or URL, empty clears)"
                        aria-label={`Icon of ${agent.name}`}
                        className="w-56"
                    />
                    <Button
                        variant="primary"
                        onClick={save}
                        disabled={role.trim() === ''}
                        pending={pending}
                        data-testid={`agents-save-${agent.name}`}
                    >
                        Save
                    </Button>
                    <Button
                        variant="ghost"
                        onClick={() => {
                            setRole(agent.role);
                            setModel(agent.model ?? '');
                            setIcon(agent.icon ?? '');
                            setEditing(false);
                        }}
                    >
                        Cancel
                    </Button>
                </div>
            ) : (
                <div className="flex flex-wrap items-center gap-2">
                    <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => setEditing(true)}
                        data-testid={`agents-edit-${agent.name}`}
                        aria-label={`Edit agent ${agent.name}`}
                    >
                        Edit
                    </Button>
                    <Button
                        variant="ghost"
                        size="sm"
                        onClick={toggleEnabled}
                        pending={pending}
                        data-testid={`agents-toggle-${agent.name}`}
                        aria-label={agent.enabled ? `Disable agent ${agent.name}` : `Enable agent ${agent.name}`}
                        title={
                            agent.enabled
                                ? 'Remove from the available-agents pool (the row stays)'
                                : 'Add back to the available-agents pool'
                        }
                    >
                        {agent.enabled ? 'Disable' : 'Enable'}
                    </Button>
                    <ConfirmPopup
                        triggerTestId={`agents-remove-${agent.name}`}
                        triggerLabel="Remove"
                        triggerAriaLabel={`Remove agent ${agent.name}`}
                        triggerTitle="Hard delete — assignments naming this agent degrade to the fallback (no FK)"
                        confirmTestId={`agents-remove-confirm-${agent.name}`}
                        heading={`Remove agent ${agent.name}?`}
                        description="Hard delete — the entry leaves the registry. Assignments naming this agent degrade to the fallback (no FK); kanbyte offers no in-app undo."
                        confirmLabel="Confirm remove"
                        pendingLabel="Removing…"
                        pending={pending}
                        onConfirm={remove}
                    />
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
            <TextInput
                type="text"
                value={name}
                onChange={(event) => setName(event.target.value)}
                placeholder="Name (unique)"
                aria-label="New agent name"
                className="w-40"
            />
            <TextInput
                type="text"
                value={role}
                onChange={(event) => setRole(event.target.value)}
                placeholder="Role (required)"
                aria-label="New agent role"
                className="w-48"
            />
            <TextInput
                type="text"
                value={model}
                onChange={(event) => setModel(event.target.value)}
                placeholder="Model pin (optional)"
                aria-label="New agent model pin"
                className="w-56"
            />
            <TextInput
                type="text"
                value={icon}
                onChange={(event) => setIcon(event.target.value)}
                placeholder="Icon (optional)"
                aria-label="New agent icon"
                className="w-44"
            />
            <Button
                variant="primary"
                onClick={add}
                disabled={name.trim() === '' || role.trim() === ''}
                pending={pending}
                pendingLabel="Adding…"
                data-testid="agents-add"
            >
                Add agent
            </Button>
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
 *  prompt-variables item 2). Editing is auto-save (§9 — the save-behaviour
 *  unification): the content editor DEBOUNCES (~1s idle) and the model
 *  selector saves IMMEDIATELY — each fires ONE `PUT /api/prompts/{stage}`
 *  carrying {content, model} (no `config_changed`; the project's git history
 *  is the version log). The per-field outcome lands in `status` (the green/
 *  red indicator); `sourceOverride` flips the badge to `project` in place on a
 *  successful save (no reload per change). The prompts parity endpoints (no
 *  human-only path); failures toast through the shared channel AND the row's
 *  indicator, and the field's value stays for correction. */
function StagePromptRow({
    prompt,
    filtering,
    draft,
    modelDraft,
    status,
    sourceOverride,
    discovery,
    modelError,
    modelsRetrying,
    onRetryModels,
    onContentEdit,
    onModelEdit,
    onRestored,
}: {
    prompt: StagePromptResource;
    filtering: boolean;
    /** The page-level draft: null until the user edits (null-following — the
     *  editor shows the resolved content). */
    draft: string | null;
    /** The page-level MODEL draft: an absent key follows the resolved model
     *  (null = unset); a string is the explicit pick; `''` is the explicit
     *  "Use default" (unset) choice. */
    modelDraft: string | null | undefined;
    /** The per-field save outcome (§9.3) — undefined until the row's first
     *  save result. */
    status: FieldStatus | undefined;
    /** The client-side badge flip to `project` on a successful save (§9 —
     *  in-place row; the server re-resolves on the next full load). */
    sourceOverride: 'project' | undefined;
    /** The SHARED page-level `GET /api/models` discovery (task 5.2 — no
     *  second fetch): the selector's options; null while in flight or degraded
     *  (the "Use default" option stays — never a dead end). */
    discovery: ModelDiscovery | null;
    /** The model-retrieval failure's {status-code} token
     *  (surface-model-retrieval-failures) — drives this row's refresh icon +
     *  amber error beneath the selector (the row shows NO warning on failure
     *  today; this ADDS it — task 2.2). */
    modelError: string | null;
    /** The retry in flight (the refresh icon disables while it runs). */
    modelsRetrying: boolean;
    /** The refresh icon's handler — re-runs the retrieval IN PLACE. */
    onRetryModels: () => void;
    /** The content editor's edit (DEBOUNCED save — §9.1): writes the draft +
     *  schedules the ~1s-idle PUT. */
    onContentEdit: (stage: string, value: string) => void;
    /** The model selector's edit (IMMEDIATE save — §9): fires the PUT on
     *  change. */
    onModelEdit: (stage: string, value: string) => void;
    /** The Restore default's outcome (the page resets the content draft and
     *  reports through the per-field channel). */
    onRestored: (stage: string, ok: boolean, message: string | null, prerequisite?: PrerequisiteRef) => void;
}) {
    // NULL-FOLLOWING: the editor shows the resolved content until the user
    // edits. A successful restore resets the draft to null, so the post-reload
    // prop content (the restored stock) is what renders; a FAILED save keeps
    // the draft for correction (the row's indicator reds with the API's
    // message — the registry pane's pattern).
    const value = draft ?? prompt.content;
    // The badge's tier: the client-side flip once a save landed (§9).
    const effectiveSource = sourceOverride ?? prompt.source;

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
    // NOTHING. Restore stays PER-ROW (it is not an edit — §9 keeps it out of
    // the auto-save path). The outcome reports through the PER-FIELD channel
    // (§9.3): the page resets the content draft + greens the row; the reload
    // re-resolves (the restored stock lands IN the project file — the badge
    // reads `project`).
    const [restoring, setRestoring] = useState(false);
    const restore = async (): Promise<boolean> => {
        setRestoring(true);
        const result = await performActionDetailed(
            `/api/prompts/${prompt.stage}/restore-default`,
            { method: 'POST' },
            `Could not restore the ${prompt.stage} prompt ({status}).`,
        );
        setRestoring(false);
        onRestored(prompt.stage, result.ok, result.message, result.prerequisite);
        if (result.ok) {
            router.reload();
        }
        return result.ok;
    };

    return (
        <li
            data-testid={`stage-prompt-row-${prompt.stage}`}
            data-match={filtering ? 'true' : undefined}
            className={`flex flex-col gap-2 py-3 ${
                filtering ? MATCH_HIGHLIGHT : 'border-b border-zinc-100 last:border-b-0 dark:border-zinc-800'
            }`}
        >
            <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium capitalize">{prompt.stage}</span>
                <Badge
                    tone={effectiveSource === 'project' ? 'success' : 'muted'}
                    testId={`stage-prompt-source-${prompt.stage}`}
                    title={`This prompt resolves from the ${
                        effectiveSource === 'project' ? "project's committed file" : 'embedded stock default'
                    }`}
                >
                    {effectiveSource}
                </Badge>
                {/* The per-field save outcome (§9.3) — scoped to THIS row. */}
                <SaveStatus status={status} testId={`stage-prompt-save-status-${prompt.stage}`} />
                {/* The per-stage model selector (task 5.2): a STRUCTURED field
                    (the textarea edits content; the select edits the model —
                    the pick writes `providerID/modelID`, `''` = unset). The
                    same closed-control constraint as the registry's selects
                    (min-w-0 + max-w bound + truncation; the title carries the
                    full value). The visible "Agent" label (owner-directed
                    fold-in — no-delta, bc123a1/869fd2c precedent) sits
                    immediately before the select: it names what the dropdown
                    picks, so "Use default" reads as "use the default agent".
                    The OPTIONS are unchanged. The pick saves IMMEDIATELY
                    (§9 — the change fires the PUT; no Save click). */}
                <span className="ml-auto flex flex-wrap items-center gap-1.5">
                    <span className="text-xs font-medium text-zinc-500 dark:text-zinc-400">Agent</span>
                    <SelectInput
                        value={modelValue}
                        onChange={(event) => onModelEdit(prompt.stage, event.target.value)}
                        data-testid={`stage-prompt-model-${prompt.stage}`}
                        aria-label={`${prompt.stage} model`}
                        title={
                            modelValue === '' ? 'Use the default model — the spawn pin chain falls through' : modelValue
                        }
                        className="min-w-0 max-w-64 truncate"
                    >
                        <option value="">Use default</option>
                        {modelChoices.map((choice) => (
                            <option key={choice.value} value={choice.value}>
                                {choice.label}
                            </option>
                        ))}
                    </SelectInput>
                    {/* The model-retrieval failure surfacing
                        (surface-model-retrieval-failures task 2.2 — the row
                        shows NO warning on failure today; this ADDS it): the
                        refresh icon sits BESIDE the selector and re-runs the
                        retrieval IN PLACE. "Use default" stays (never a dead
                        end). */}
                    {modelError !== null && (
                        <Button
                            variant="ghost"
                            size="sm"
                            icon={<RefreshIcon />}
                            onClick={onRetryModels}
                            disabled={modelsRetrying}
                            aria-label={`Refresh the discovered models for the ${prompt.stage} prompt`}
                            title={modelsRetrying ? 'Refreshing the model list…' : 'Refresh the model list'}
                            data-testid={`stage-prompt-model-refresh-${prompt.stage}`}
                        />
                    )}
                </span>
            </div>
            {/* The amber error (BENEATH the selector — the same token + the
                owner's literal template as the settings row's; {status-code}
                the retrieval's actual HTTP status). */}
            {modelError !== null && (
                <p data-testid={`stage-prompt-model-error-${prompt.stage}`} className="text-xs text-warning-text">
                    Error: {modelError}. No models found. Refresh to try again.
                </p>
            )}
            <TextArea
                value={value}
                onChange={(event) => onContentEdit(prompt.stage, event.target.value)}
                data-testid={`stage-prompt-editor-${prompt.stage}`}
                aria-label={`${prompt.stage} prompt`}
                rows={8}
                spellCheck={false}
                className="w-full font-mono"
            />
            {/* The row's only action: Restore default (per-row — §9 keeps it
                OUT of the auto-save path; it is not an edit). The EDITS save
                automatically (the editor debounced, the model select
                immediate). */}
            <div className="flex items-center justify-end gap-2">
                <ConfirmPopup
                    triggerTestId={`stage-prompt-restore-${prompt.stage}`}
                    triggerLabel="Restore default"
                    triggerTitle="Copy kanbyte's embedded stock content into the project file (the file remains — diffable in git; the model selection is preserved)"
                    popupTestId={`stage-prompt-restore-confirm-${prompt.stage}`}
                    heading={`Restore the ${prompt.stage} prompt?`}
                    description={`The ${prompt.stage} prompt's CONTENT will be OVERWRITTEN with kanbyte's stock default — your model selection is PRESERVED. Kanbyte offers no undo in-app for the content; if the file is committed to git, you can restore it from its history.`}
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
 *  carry the editors + selectors + Restore default; the EDITS save
 *  AUTOMATICALLY (§9 — the content editor debounced, the model selector
 *  immediate; ONE `PUT /api/prompts/{stage}` per changed stage, content +
 *  model together, no `config_changed`). */
function StagePromptsPane({
    prompts,
    filtering,
    filter,
    drafts,
    modelDrafts,
    statuses,
    sourceOverrides,
    discovery,
    modelError,
    modelsRetrying,
    onRetryModels,
    onContentEdit,
    onModelEdit,
    onRestored,
}: {
    prompts: StagePromptResource[];
    filtering: boolean;
    filter: string;
    /** The page-level prompt drafts — the editors' values (§9: the debounced
     *  save carries them). */
    drafts: Record<string, string>;
    /** The page-level MODEL drafts (task 5.2) — the immediate save carries
     *  them alongside the content (ONE PUT per changed stage). */
    modelDrafts: Record<string, string | null>;
    /** The per-field save outcomes (§9.3), keyed `prompt:{stage}`. */
    statuses: Record<string, FieldStatus | undefined>;
    /** The client-side badge flips to `project` (§9 — in-place rows). */
    sourceOverrides: Record<string, 'project' | undefined>;
    /** The SHARED page-level `GET /api/models` discovery (task 5.2 — no
     *  second fetch): the rows' model selectors' options. */
    discovery: ModelDiscovery | null;
    /** The model-retrieval failure's {status-code} token
     *  (surface-model-retrieval-failures) — every row's selector surfaces it
     *  (ONE shared fetch feeds them all; the surfacing rides the shared
     *  outcome). */
    modelError: string | null;
    /** The retry in flight (the refresh icons disable while it runs). */
    modelsRetrying: boolean;
    /** The refresh icons' handler — re-runs the retrieval IN PLACE. */
    onRetryModels: () => void;
    /** The content editor's edit (DEBOUNCED — §9.1). */
    onContentEdit: (stage: string, value: string) => void;
    /** The model selector's edit (IMMEDIATE — §9). */
    onModelEdit: (stage: string, value: string) => void;
    /** The Restore default's outcome (the page resets the content draft). */
    onRestored: (stage: string, ok: boolean, message: string | null, prerequisite?: PrerequisiteRef) => void;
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
                            <Badge tone="success">substituted at delivery</Badge>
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
                            <Badge tone="neutral">literal — runtime</Badge>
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
                            <Badge tone="neutral">literal — roster naming</Badge>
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
                <Card as="ul" data-testid="stage-prompts-list" className="mt-4 px-4">
                    {prompts.map((prompt) => (
                        <StagePromptRow
                            key={prompt.stage}
                            prompt={prompt}
                            filtering={filtering}
                            draft={drafts[prompt.stage] ?? null}
                            modelDraft={modelDrafts[prompt.stage]}
                            status={statuses[`prompt:${prompt.stage}`]}
                            sourceOverride={sourceOverrides[prompt.stage]}
                            discovery={discovery}
                            modelError={modelError}
                            modelsRetrying={modelsRetrying}
                            onRetryModels={onRetryModels}
                            onContentEdit={onContentEdit}
                            onModelEdit={onModelEdit}
                            onRestored={onRestored}
                        />
                    ))}
                </Card>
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
            <span className={`h-2 w-2 rounded-full ${connected ? 'bg-success' : 'bg-warning'}`} aria-hidden="true" />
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

    // The nav sections (add-stage-prompt-files): the registry groups PLUS the
    // dedicated Prompts section rendered before Developer (the
    // Developer-last invariant — the settings shell's MODIFIED requirement:
    // dedicated sections follow their own requirements). A missing Developer
    // (never, per the invariant) would append the dedicated section last
    // instead.
    //
    // Essential-first pinning (enforce-config-dependencies Batch E decision
    // 15): every group CARRYING an essential setting (data-driven off the
    // serialized `essential` field — the set grows → the ordering follows)
    // leads the section nav, STRUCTURALLY (regardless of set state — the
    // owner: "the essential config needs to be at the top"; the confirmed
    // scope reading = GROUP/section ordering, not row-order within a
    // section). Registry order is preserved among the rest (the two filtered
    // lists each keep their order), and the Prompts-before-Developer
    // invariant is unchanged (the pinned group leads ABOVE Prompts; Developer
    // stays last). The default-on-arrival section stays the FIRST REGISTRY
    // group (Appearance — the settings.spec invariant; the nav order does NOT
    // move the arrival — see the active init below).
    const carriesEssential = (group: { items: SettingResource[] }): boolean =>
        group.items.some((item) => item.essential);
    const navGroups = [...groups.filter(carriesEssential), ...groups.filter((group) => !carriesEssential(group))];
    const navSections: { name: string; dedicated: boolean }[] = [];
    let promptsInserted = false;
    for (const group of navGroups) {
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
        // The fallback stays the FIRST REGISTRY group (groups[0] — Appearance
        // today): the essential-first nav pinning (Batch E decision 15) is a
        // NAV-order change, NOT an arrival change — the settings.spec
        // "Appearance stays the default-on-arrival section" invariant holds.
        return match?.name ?? groups[0]?.name ?? '';
    });
    const [filter, setFilter] = useState('');
    // The field values: CHANGED values only, keyed by setting key (the
    // controls' value state). Under auto-save (§9) a draft is NO LONGER a
    // pending bulk save — it is the field's current value; a text field's
    // unsaved text IS its draft until the debounce fires. Inertia preserves
    // client state across router.reload(), so a failed field's value survives
    // for correction (the Clear/Restore reloads).
    const [drafts, setDrafts] = useState<Record<string, string>>({});
    // The per-field save outcomes (§9.3 — the green/red indicator): keyed by
    // setting key / `prompt:{stage}`. The lifecycle is §10's (the owner's
    // cycle-2 directive): GREEN fades out + auto-dismisses ~3s after landing;
    // RED STAYS (no fade, no timer, no clear-on-edit) until the field's next
    // save lands.
    const [fieldStatus, setFieldStatus] = useState<Record<string, FieldStatus | undefined>>({});
    // The client-side source flips (§9 — the row reflects its saved value IN
    // PLACE, no reload per change): a successful registry PUT flips the row's
    // badge to `file`; a successful prompts PUT flips the stage badge to
    // `project`. The server re-resolves on the next full load (thin client).
    const [sourceOverrides, setSourceOverrides] = useState<Record<string, SettingResource['source'] | undefined>>({});
    const [promptOverrides, setPromptOverrides] = useState<Record<string, 'project' | undefined>>({});
    // The debounce timers (§9.1 — ~1s idle, one PUT per field): page-level so
    // a pending save survives a section switch; cancelled on unmount (leaving
    // the page discards an unsaved pending edit — the pre-bar model's page-
    // state semantics).
    const settingTimers = useRef<Record<string, ReturnType<typeof setTimeout>>>({});
    const promptTimers = useRef<Record<string, ReturnType<typeof setTimeout>>>({});
    // The §10 indicator-lifecycle timers (the GREEN fade/dismiss), keyed by
    // setting key / `prompt:{stage}` — declared here (with the debounce
    // timers) so the unmount cleanup covers them; writeStatus manages them.
    const statusTimers = useRef<
        Record<string, { fade?: ReturnType<typeof setTimeout>; dismiss?: ReturnType<typeof setTimeout> }>
    >({});
    useEffect(
        () => () => {
            for (const timer of Object.values(settingTimers.current)) {
                clearTimeout(timer);
            }
            for (const timer of Object.values(promptTimers.current)) {
                clearTimeout(timer);
            }
            for (const timers of Object.values(statusTimers.current)) {
                clearTimeout(timers.fade);
                clearTimeout(timers.dismiss);
            }
        },
        [],
    );
    // The prompt drafts (refine-settings-ux-and-prompt-variables item 5): the
    // Prompts pane's content edits, keyed by stage. NULL-FOLLOWING per row: an
    // absent key reads the resolved content; a key holds the edited text (the
    // page clears it on a successful restore — the row re-resolves).
    const [promptDrafts, setPromptDrafts] = useState<Record<string, string>>({});
    // The MODEL drafts (refine-settings-prompts-and-stage-models task 5.2):
    // the second dimension of the Prompts pane, keyed by stage. An ABSENT key
    // follows the resolved model (null = unset); a string is the explicit
    // pick; `''` is the explicit "Use default" (unset) choice. The model
    // selector saves IMMEDIATELY (§9); the content debounce carries the
    // CURRENT model dimension with the written content (the whole-file write).
    const [modelDrafts, setModelDrafts] = useState<Record<string, string | null>>({});
    // The model-draft mirror for the content debounce's FIRE-TIME read (the
    // timer closure would otherwise capture a stale map — a model pick between
    // the edit and the fire must ride the PUT).
    const modelDraftsRef = useRef(modelDrafts);
    useEffect(() => {
        modelDraftsRef.current = modelDrafts;
    }, [modelDrafts]);

    // The discovered-models listing (add-file-driven-config D8): fetched once
    // on mount (a live query — the listing is NOT cached); the graceful ladder
    // means a failed/degraded fetch leaves the picker empty and manual entry
    // available. The endpoint answers `{models, default, location, warning}`.
    //
    // Failure surfacing + retry (surface-model-retrieval-failures): the fetch
    // captures the outcome — a HARD FAILURE (non-ok response / network error)
    // or an EMPTY LISTING (no model name from the listing NOR a readable
    // default) sets `modelError`, the amber error's {status-code} token: the
    // retrieval's ACTUAL HTTP status (the common graceful-ladder mode is 200 +
    // empty + warning, so the status then reads 200 — faithful to the owner's
    // literal pin), or "network" when the fetch threw (no status exists — the
    // recorded builder decision, task 1.2). The refresh icon re-runs this IN
    // PLACE (no router.reload(); task 1.1); success populates the dropdowns
    // and clears the error (task 2.3). The passive settings-model-warning text
    // COEXISTS (recorded decision, task 2.4 — subsuming it would lose its
    // diagnostic; the empty-listing body stays in `discovery` so its warning
    // keeps rendering alongside the amber error).
    //
    // Batch 2: the return value carries the outcome (true = the error state
    // is clear) — the bounded landing retry below reads it (decision 12).
    const [discovery, setDiscovery] = useState<ModelDiscovery | null>(null);
    const [modelError, setModelError] = useState<string | null>(null);
    const [modelsRetrying, setModelsRetrying] = useState(false);

    const loadModels = useCallback(async (): Promise<boolean> => {
        setModelsRetrying(true);
        try {
            const response = await fetch('/api/models', { headers: { Accept: 'application/json' } });
            if (!response.ok) {
                // Hard failure: the dropdowns carry no models — discovery drops
                // to null (the picker hides / the stage selectors keep "Use
                // default") and the status + retry surface.
                setDiscovery(null);
                setModelError(String(response.status));
                return false;
            }
            const body = (await response.json()) as ModelDiscovery;
            if (!discoveryHasModelNames(body)) {
                // Empty listing: the body STAYS in discovery so the passive
                // warning text (reading discovery.warning) coexists with the
                // amber error (the recorded coexist call).
                setDiscovery(body);
                setModelError(String(response.status));
                return false;
            }
            setDiscovery(body);
            setModelError(null);
            return true;
        } catch {
            // Network-level failure (no HTTP status): the recorded fallback is
            // "network" — it fills the amber template's {status-code} slot.
            setDiscovery(null);
            setModelError('network');
            return false;
        } finally {
            setModelsRetrying(false);
        }
    }, []);

    // The bounded LANDING retry (surface-model-retrieval-failures Batch 2,
    // decision 12 — the owner's "1 retry attempt at the point of landing ...
    // can't go in an infinate error loop"): when the INITIAL mount fetch fails
    // (any error-state mode: non-ok / network / empty), fire EXACTLY ONE
    // automatic in-place retry — the saved click. The retry NEVER retries
    // itself (its outcome is not inspected — the chain ends here), so after a
    // failed auto-retry the error is TERMINAL until the user acts; the manual
    // refresh stays unbounded (an explicit click is the user's agency, never
    // a loop). Settings-page-only (decision 13 — the wizard's own fetch path
    // carries no retry). The landingAttempted guard keeps "at most once per
    // page load" structural (a dev-mode double-mount included).
    const landingAttempted = useRef(false);
    useEffect(() => {
        if (landingAttempted.current) {
            return;
        }
        landingAttempted.current = true;
        void (async () => {
            const recovered = await loadModels();
            if (!recovered) {
                await loadModels();
            }
        })();
    }, [loadModels]);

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
    // The `set` path (§9.2) is the SAME mechanism — the Appearance pane's
    // theme select rides it, so the theme applies without a Save click or a
    // manual refresh.
    const { theme, toggle, set: setThemeOptimistic } = useTheme();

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

    // --- auto-save (save-behaviour unification §9) -------------------------

    // The per-field status writers (§9.3; the lifecycle per §10 — the
    // owner's cycle-2 directive): GREEN ("saved") fades out + auto-dismisses
    // ~3s after landing — the fade stage at 2.6s (the opacity transition),
    // the unmount at 3s. RED ("failed") gets NO timer: it MUST STAY (no
    // fade, no clear-on-edit) until the field's next save lands — that
    // save's writeStatus replaces it (success → GREEN, which then fades;
    // failure → the new API message, still persisting). A GREEN write
    // cancels the key's pending timers first (a fast re-save restarts its
    // own ~3s lifecycle); a FAILED write cancels any pending GREEN
    // fade/unmount (the stale timer must never kill the newer RED).
    // (statusTimers is declared with the debounce timers above — the unmount
    // cleanup covers it.)
    const clearStatusTimers = (key: string): void => {
        const timers = statusTimers.current[key];
        if (timers !== undefined) {
            clearTimeout(timers.fade);
            clearTimeout(timers.dismiss);
            delete statusTimers.current[key];
        }
    };
    const writeStatus = (key: string, status: FieldStatus): void => {
        clearStatusTimers(key);
        setFieldStatus((current) => ({ ...current, [key]: status }));
        if (status.state !== 'saved') {
            return;
        }
        statusTimers.current[key] = {
            fade: setTimeout(() => {
                setFieldStatus((current) => {
                    const entry = current[key];
                    if (entry === undefined || entry.state !== 'saved') {
                        // A newer RED landed — it never fades.
                        return current;
                    }
                    return { ...current, [key]: { ...entry, fading: true } };
                });
            }, SAVE_FEEDBACK_FADE_MS),
            dismiss: setTimeout(() => {
                setFieldStatus((current) => {
                    const entry = current[key];
                    if (entry === undefined || entry.state !== 'saved') {
                        // A newer RED landed after all — it STAYS.
                        return current;
                    }
                    const next = { ...current };
                    delete next[key];
                    return next;
                });
            }, SAVE_FEEDBACK_MS),
        };
    };

    // The server-current value mirrors (the guard's truth): a successful save
    // updates them — the page prop stays STALE after an in-place save (no
    // reload per change, §9), so "did this edit change anything?" compares
    // against the last SAVED value, falling back to the resolved prop. Without
    // the mirror, an edit back to the prop's (stale) value would skip its PUT
    // and desync the row from the server.
    const savedSettings = useRef<Record<string, string>>({});
    const savedPromptContent = useRef<Record<string, string>>({});
    const savedPromptModel = useRef<Record<string, string | null>>({});

    // ONE `PUT /api/settings/{key}` per changed field (§9.1 — the parity
    // endpoint; one `config_changed` per changed key, the audit stays
    // per-key). The outcome reports through the per-field channel (§9.3):
    // GREEN + the client-side source flip on success (the row reflects its
    // saved value IN PLACE — no reload per change); RED + the API's message on
    // failure (the field's value stays for correction). A value EQUAL to the
    // server-current one is no change: no request, no event.
    const saveSetting = async (key: string, value: string): Promise<void> => {
        const setting = settings.find((item) => item.key === key);
        if (setting === undefined || setting.secret) {
            return;
        }
        if (value === (savedSettings.current[key] ?? resolvedText(setting))) {
            return;
        }
        const result = await performActionDetailed(
            `/api/settings/${key}`,
            { method: 'PUT', body: JSON.stringify({ value }) },
            `Could not save ${key} ({status}).`,
        );
        if (result.ok) {
            savedSettings.current[key] = value;
            setSourceOverrides((current) => ({ ...current, [key]: 'file' }));
            writeStatus(key, { state: 'saved' });
        } else {
            writeStatus(key, {
                state: 'failed',
                message: result.message ?? undefined,
                prerequisite: result.prerequisite,
            });
        }
    };

    // The Appearance pane's theme select (§9.2): the SHARED optimistic
    // lib/theme path (the same mechanism as the board/header toggle — DOM flip
    // + PUT, revert + surfaced error on failure), so the theme applies WITHOUT
    // a Save click or a manual refresh. The outcome reports through the row's
    // per-field indicator (§9.3); the select's value follows the theme state
    // (a failed write reverts it — the shared path's revert).
    const saveThemeField = async (value: string): Promise<void> => {
        const result = await setThemeOptimistic(value === 'dark' ? 'dark' : 'light');
        if (result.ok) {
            savedSettings.current['theme'] = value === 'dark' ? 'dark' : 'light';
            setSourceOverrides((current) => ({ ...current, theme: 'file' }));
            writeStatus('theme', { state: 'saved' });
        } else {
            writeStatus('theme', { state: 'failed', message: result.message ?? undefined });
        }
    };

    // The immediate-save dispatcher (§9.1 — selects, toggles, the model
    // picker): the edit writes the field's value (the row reflects the new
    // value IN PLACE — the spec's contract), then the theme key rides the
    // optimistic theme path and every other key fires its PUT on change. The
    // indicator's lifecycle is §10's: the edit does NOT clear the status — a
    // still-visible GREEN runs its own ~3s fade/dismiss, a RED STAYS until
    // this edit's save outcome replaces it.
    const onImmediateSave = (key: string, value: string): void => {
        setDraft(key, value);
        if (key === 'theme') {
            void saveThemeField(value);
            return;
        }
        void saveSetting(key, value);
    };

    // The text-input debounce (§9.1 — "~1s idle", NOT per keystroke): the edit
    // writes the draft (the field's value state); ~1s after the LAST
    // keystroke the value PUTs (one per field). The indicator's lifecycle is
    // §10's: the edit does NOT clear the status (a GREEN runs its own fade; a
    // RED stays until this edit's save outcome replaces it).
    const onDebouncedSave = (key: string, value: string): void => {
        setDraft(key, value);
        clearTimeout(settingTimers.current[key]);
        settingTimers.current[key] = setTimeout(() => {
            void saveSetting(key, value);
        }, SAVE_DEBOUNCE_MS);
    };

    // The Clear override's outcome (§9.3 — the same per-field channel): on
    // success the draft + the source flip + the saved-value mirror drop (the
    // reload re-resolves the row — the value falls back to the built-in
    // default) and the row greens; on failure the indicator reds with the
    // API's message (the dialog stays open for correction).
    const onCleared = (key: string, ok: boolean, message: string | null): void => {
        if (ok) {
            delete savedSettings.current[key];
            setDrafts((current) => {
                const next = { ...current };
                delete next[key];
                return next;
            });
            setSourceOverrides((current) => {
                const next = { ...current };
                delete next[key];
                return next;
            });
            writeStatus(key, { state: 'saved' });
        } else {
            writeStatus(key, { state: 'failed', message: message ?? undefined });
        }
    };

    // --- the Prompts pane's auto-save (§9) ---------------------------------

    // ONE `PUT /api/prompts/{stage}` per changed stage, body `{content,
    // model}` (the model rides the file's F1-A frontmatter; `null` = unset —
    // the wire value is a string or null). An UNCHANGED dimension rides its
    // RESOLVED value (a content-only edit preserves the stage's model; a
    // model-only edit preserves the content — the PUT is a whole-file write).
    // NO `config_changed` (the project's git history is the version log — the
    // cargo side pins the no-event leg, tests/api_prompts.rs). The outcome
    // reports through the row's per-field indicator (§9.3): GREEN + the badge
    // flip to `project` in place on success; RED + the API's message on
    // failure (the field's value stays for correction).
    const savePromptStage = async (stage: string, content: string, model: string | null): Promise<void> => {
        const result = await performActionDetailed(
            `/api/prompts/${stage}`,
            { method: 'PUT', body: JSON.stringify({ content, model }) },
            `Could not save the ${stage} prompt ({status}).`,
        );
        const statusKey = `prompt:${stage}`;
        if (result.ok) {
            savedPromptContent.current[stage] = content;
            savedPromptModel.current[stage] = model;
            setPromptOverrides((current) => ({ ...current, [stage]: 'project' }));
            writeStatus(statusKey, { state: 'saved' });
        } else {
            writeStatus(statusKey, {
                state: 'failed',
                message: result.message ?? undefined,
                prerequisite: result.prerequisite,
            });
        }
    };

    // The content editor's edit (DEBOUNCED — §9.1): the edit writes the
    // null-following draft; ~1s after the last keystroke the content PUTs —
    // carrying the CURRENT model dimension (the fire-time read through the
    // ref mirror: a model pick between the edit and the fire must ride the
    // PUT). A content value equal to the server-current one with the model
    // dimension untouched is no change: no write, no git noise. The indicator's
    // lifecycle is §10's: the edit does NOT clear the row's status (a GREEN
    // runs its own fade; a RED stays until this edit's save outcome replaces
    // it).
    const onPromptContentEdit = (stage: string, value: string): void => {
        setPromptDraft(stage, value);
        clearTimeout(promptTimers.current[stage]);
        promptTimers.current[stage] = setTimeout(() => {
            const prompt = stage_prompts.find((entry) => entry.stage === stage);
            if (prompt === undefined) {
                return;
            }
            const draftModel = modelDraftsRef.current[stage];
            const model = draftModel === undefined ? undefined : draftModel === '' ? null : draftModel;
            const serverModel = savedPromptModel.current[stage] ?? prompt.model ?? null;
            const modelEqualsServer = draftModel === undefined || model === serverModel;
            const serverContent = savedPromptContent.current[stage] ?? prompt.content;
            if (value === serverContent && modelEqualsServer) {
                return;
            }
            void savePromptStage(stage, value, model ?? serverModel);
        }, SAVE_DEBOUNCE_MS);
    };

    // The model selector's edit (IMMEDIATE — §9): the pick writes the model
    // draft + fires the PUT on change — the content dimension rides its
    // current value (the whole-file write; an unsaved content edit rides
    // along, exactly as the editor shows it). The indicator's lifecycle is
    // §10's: the edit does NOT clear the row's status (a GREEN runs its own
    // fade; a RED stays until this edit's save outcome replaces it).
    const onPromptModelEdit = (stage: string, value: string): void => {
        setModelDraft(stage, value);
        const prompt = stage_prompts.find((entry) => entry.stage === stage);
        if (prompt === undefined) {
            return;
        }
        const content = promptDrafts[stage] ?? prompt.content;
        void savePromptStage(stage, content, value === '' ? null : value);
    };

    // The Restore default's outcome (§9.3): on success the content draft drops
    // (the row re-resolves to the restored stock — the reload) + the saved-
    // value mirrors reset (the fresh prop is the truth again) and the row
    // greens; the model selection SURVIVES (F3-i — its draft stays). On
    // failure the indicator reds with the API's message (the dialog stays open
    // for correction).
    const onPromptRestored = (
        stage: string,
        ok: boolean,
        message: string | null,
        prerequisite?: PrerequisiteRef,
    ): void => {
        if (ok) {
            delete savedPromptContent.current[stage];
            delete savedPromptModel.current[stage];
            setPromptDraft(stage, null);
            writeStatus(`prompt:${stage}`, { state: 'saved' });
        } else {
            writeStatus(`prompt:${stage}`, {
                state: 'failed',
                message: message ?? undefined,
                prerequisite,
            });
        }
    };

    return (
        <>
            <Head title="Kanbyte Settings" />

            <div className="flex min-h-screen flex-col bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
                <header className="flex items-center gap-4 border-b border-zinc-200 bg-white px-6 py-3 dark:border-zinc-800 dark:bg-zinc-900">
                    {/* Left side (refine-settings-ux-and-prompt-variables item
                        3): the Kanbyte brand — the board header's treatment
                        verbatim — with the "Settings" page label muted beside
                        it (the pane headings stay as they are). The mark is
                        ALSO the nav home (§10/D10 — off `/` the click
                        navigates to `/`; BrandMarkNav owns the rule). The
                        "← Board" button is REMOVED: the close-x (right) is
                        the SOLE exit — the brand mark joins the exit paths
                        additively (the h1 + accessible name survive). */}
                    <h1 className="text-lg font-semibold">
                        <BrandMarkNav />
                    </h1>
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
                        {/* Theme toggle (D4 — the board's contract verbatim;
                            REVERTED to the icon button per the owner's SECOND
                            ruling in establish-design-system-and-ui-consistency
                            D4b): the icon shows the TARGET (sun → light, moon →
                            dark); aria-pressed IS the dark state; the token
                            system's icon-button treatment via the Button
                            primitive. The toggle writes optimistically through
                            PUT /api/settings/theme (revert + toast on failure —
                            lib/theme; the write is unchanged, D8). */}
                        <Button
                            variant="ghost"
                            icon={theme === 'dark' ? <SunIcon /> : <MoonIcon />}
                            onClick={toggle}
                            aria-label={theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
                            title={theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
                            aria-pressed={theme === 'dark'}
                            data-testid="settings-theme-toggle"
                        />
                        {/* Close-x (D3; item 3 reconciled): the project's
                            XIcon (not a raw "×"), labelled "Close settings",
                            navigating to the board — the settings page's SOLE
                            exit (the "← Board" button is removed). */}
                        <Button
                            variant="ghost"
                            icon={<XIcon />}
                            onClick={() => router.visit('/')}
                            aria-label="Close settings"
                            title="Close settings"
                            data-testid="settings-close"
                        />
                    </div>
                </header>

                <main className="mx-auto w-full max-w-5xl flex-1 px-6 py-8">
                    <div className="flex flex-col gap-6 md:flex-row">
                        <div className="md:w-56 md:shrink-0">
                            <TextInput
                                type="search"
                                value={filter}
                                onChange={(event) => setFilter(event.target.value)}
                                data-testid="settings-filter"
                                aria-label="Filter settings"
                                placeholder="Filter settings…"
                                className="mb-3 w-full"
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
                                            className={`rounded px-3 py-1.5 text-left text-sm ${FOCUS_RING} ${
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

                        {/* The content column: NO sticky action bar (§9 — the
                            save-behaviour unification removed the bar + its
                            settings-save/settings-cancel testids; every save
                            is automatic and per-field, the rows carry their
                            own green/red outcome indicators). */}
                        <div className="flex min-w-0 flex-1 flex-col gap-4">
                            {activeIsPrompts ? (
                                <StagePromptsPane
                                    prompts={promptsRows}
                                    filtering={filtering}
                                    filter={filter.trim()}
                                    drafts={promptDrafts}
                                    modelDrafts={modelDrafts}
                                    statuses={fieldStatus}
                                    sourceOverrides={promptOverrides}
                                    discovery={discovery}
                                    modelError={modelError}
                                    modelsRetrying={modelsRetrying}
                                    onRetryModels={loadModels}
                                    onContentEdit={onPromptContentEdit}
                                    onModelEdit={onPromptModelEdit}
                                    onRestored={onPromptRestored}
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
                                            <Card as="ul" className="mt-4 px-4">
                                                {paneItems.map((setting) => (
                                                    <SettingDraft
                                                        key={setting.key}
                                                        setting={setting}
                                                        poolNames={poolNames}
                                                        discovery={discovery}
                                                        modelError={modelError}
                                                        modelsRetrying={modelsRetrying}
                                                        onRetryModels={loadModels}
                                                        // The theme row's value IS the
                                                        // live theme state (§9.2 — the
                                                        // optimistic path's select); every
                                                        // other row reads its draft (the
                                                        // resolved value until edited).
                                                        draft={setting.key === 'theme' ? theme : draftFor(setting)}
                                                        status={fieldStatus[setting.key]}
                                                        sourceOverride={sourceOverrides[setting.key]}
                                                        onImmediateSave={onImmediateSave}
                                                        onDebouncedSave={onDebouncedSave}
                                                        onCleared={onCleared}
                                                        filtering={filtering}
                                                    />
                                                ))}
                                            </Card>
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
                                                <Card as="ul" data-testid="agents-list" className="px-4">
                                                    {agents.length === 0 ? (
                                                        <li className="py-3 text-sm text-zinc-500 dark:text-zinc-400">
                                                            No agents registered yet — a fresh database starts empty;
                                                            add the first one below.
                                                        </li>
                                                    ) : (
                                                        agents.map((agent) => (
                                                            <AgentRow key={agent.name} agent={agent} />
                                                        ))
                                                    )}
                                                </Card>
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
                                                    kanbyte.env is read once into the process cache — saves write
                                                    through, but a hand edit needs a flush to reach the running app (no
                                                    file watcher).
                                                </p>
                                                <Button
                                                    variant="primary"
                                                    onClick={() => void flushCache()}
                                                    pending={flushing}
                                                    pendingLabel="Flushing…"
                                                    data-testid="settings-flush-cache"
                                                >
                                                    Flush config cache
                                                </Button>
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

                                        {/* The Project info section (enforce-config-
                                        dependencies Batch F task 7.5): the short-and-
                                        sweet orientation copy — the three PINNED facts
                                        (the docroot / the settings file tier / the
                                        prompt-file path). Guidance, NOT a gate (the
                                        guidance-never-gate doctrine — the picker + the
                                        manual input remain the paths to set
                                        project_dir); dark-mode correct. */}
                                        {activeGroup.name === 'Project' && (
                                            <div className="mt-6" data-testid="settings-project-info">
                                                <h3 className="mb-2 text-xs font-semibold uppercase tracking-wide text-zinc-400 dark:text-zinc-500">
                                                    About the project folder
                                                </h3>
                                                <ul className="list-disc space-y-1 pl-4 text-sm text-zinc-600 dark:text-zinc-400">
                                                    <li>
                                                        The project folder is the docroot{' '}
                                                        <code className="text-xs">project_dir</code> points at —
                                                        prompts, workspaces, and the production files live under it.
                                                    </li>
                                                    <li>
                                                        <code className="text-xs">kanbyte.env</code> is the settings
                                                        file tier — your overrides persist there.
                                                    </li>
                                                    <li>
                                                        Prompt files are saved at{' '}
                                                        <code className="text-xs">
                                                            &lt;project_dir&gt;/kanbyte/prompts/&lt;stage&gt;.md
                                                        </code>
                                                        .
                                                    </li>
                                                </ul>
                                            </div>
                                        )}
                                    </section>
                                )
                            )}
                        </div>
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
            </div>

            <ActionToasts />
        </>
    );
}
