// The Settings page's wire types — the JSON shapes the Rust handlers send
// (design decision 13: the UI never imports backend types; props are JSON).
// The shape mirrors `src/http/handlers/settings.rs` (the D2 wire shape —
// identical to `GET /api/settings`).

/** The registry's value shapes (add-settings-page D8). */
export type SettingType = 'choice' | 'boolean' | 'integer' | 'url' | 'text' | 'secret';

/** Where an effective value came from — the resolution order's tiers
 *  (add-file-driven-config D4): kanbyte.env → built-in default; the env tier
 *  retired for settings keys (secrets stay env-only, valueless). */
export type SettingSource = 'file' | 'env' | 'default';

/** One resolved settings item — the D2 wire shape shared by the page prop
 *  and `GET /api/settings`. `value` is typed by `type` (booleans as
 *  booleans, seconds as numbers, the rest strings; null when unset); secret
 *  items carry no value (D5). */
export interface SettingResource {
    key: string;
    group: string;
    /** The group's pane helper text (redesign-settings-page D2), or null when
     *  the group carries none — the pane renders without the helper line. */
    group_description: string | null;
    label: string;
    /** The item's "what this does" line (restructure-settings-rows D1) —
     *  every key carries one (non-null; the registry's unit test pins it). */
    description: string;
    type: SettingType;
    validation: string;
    value: string | number | boolean | null;
    source: SettingSource;
    env_default: string | number | boolean | null;
    takes_effect: string;
    secret: boolean;
    /** Essential-config membership (enforce-config-dependencies Batch E):
     *  true for the ESSENTIAL set (`project_dir` today — data-driven, the set
     *  grows → the flag follows). The page pins the essential-carrying group
     *  to the TOP of the section nav + carries the amber "has to be filled
     *  in" note on unset essential rows. */
    essential: boolean;
}

/** One discovered model (add-file-driven-config D8) — the Model.Info shape
 *  `GET /api/models` presents (the proxy maps the server's flexible shapes). */
export interface DiscoveredModel {
    providerID: string;
    modelID: string;
    name: string | null;
}

/** The `GET /api/models` response — the model listing, the server's default
 *  model (raw Model.Info, readable-only), the location the listing is scoped
 *  to, and a warning when the listing degraded. Batch 2 (decision 10): the
 *  warning is the ONE GENERAL copy for every degradation mode (unreachable
 *  server / empty listing) — never a dead end: manual entry stays available. */
export interface ModelDiscovery {
    models: DiscoveredModel[];
    default: Record<string, unknown> | null;
    location: Record<string, unknown> | null;
    warning: string | null;
}

/** Where a stage's resolved prompt came from (add-stage-prompt-files): the
 *  project's committed file, or kanbyte's embedded stock default. */
export type PromptSource = 'project' | 'default';

/** One stage's resolved prompt — the wire shape shared by the page's
 *  `stage_prompts` prop and `GET /api/prompts` (the same `prompt_json`
 *  serializer; the DB `version` field is retired — git owns the history).
 *  `model`: the stage's selected model (the F1-A frontmatter `model:` key),
 *  `null` when unset — refine-settings-prompts-and-stage-models. */
export interface StagePromptResource {
    stage: string;
    content: string;
    source: PromptSource;
    model: string | null;
}
