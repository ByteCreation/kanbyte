// The Settings page's wire types — the JSON shapes the Rust handlers send
// (design decision 13: the UI never imports backend types; props are JSON).
// The shape mirrors `src/http/handlers/settings.rs` (the D2 wire shape —
// identical to `GET /api/settings`).

/** The registry's value shapes (add-settings-page D8). */
export type SettingType = 'choice' | 'boolean' | 'integer' | 'url' | 'text' | 'secret';

/** Where an effective value came from — the resolution order's tiers (D1). */
export type SettingSource = 'db' | 'env' | 'default';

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
}
