import { useEffect, useState } from 'react';
import { router } from '@inertiajs/react';

import { performActionDetailed } from '../../lib/boardActions';
import { Button } from '../ui/Button';
import { CARD_FLOATING_CLASSES } from '../ui/Card';
import { TextInput } from '../ui/TextInput';

// The quick-essential-setup guidance dialog (enforce-config-dependencies —
// the owner's "I've never seen this prompt"): while essential config
// (`project_dir`) is UNSET, the board's load shows a DISMISSIBLE dialog that
// states the dependency (config must be set before DEPENDENT ACTIONS — the
// reconciled reading, NOT "before the app can be used") and offers a direct
// project_dir input (ONE `PUT /api/settings/project_dir`). It covers the
// PARTIAL-CONFIG shape (kanbyte.env present — the /setup redirect never
// fires); the wizard owns the fresh-install shape.
//
// GUIDANCE, NEVER A GATE: dismissal (Later / Escape / backdrop) persists via
// localStorage — it never re-nags on reload — and the board stays fully
// viewable; the config-DEPENDENT actions still refuse with sign-posting until
// project_dir is set (the parity doors enforce; the amber header indicator
// stays the persistent sign-post). The dismissal flag is set ONLY on manual
// close — a successful save closes the dialog through the reload (the
// guidance is satisfied), never through the flag.

/** The persistent-dismissal flag (manual close only). */
const DISMISSAL_KEY = 'kanbyte:essential-setup-dismissed';

interface Props {
    /** The essential-config state (the board prop, data-driven off
     *  `SettingKey::ESSENTIAL`): true renders the guidance while the set is
     *  incomplete; false renders nothing (the set grows → the condition
     *  follows). */
    incomplete: boolean;
}

export function EssentialSetupDialog({ incomplete }: Props) {
    const [dismissed, setDismissed] = useState(() => {
        try {
            return window.localStorage.getItem(DISMISSAL_KEY) === 'true';
        } catch {
            // Private mode / blocked storage — the dialog simply shows again.
            return false;
        }
    });
    const [saved, setSaved] = useState(false);
    const [value, setValue] = useState('');
    const [saving, setSaving] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const open = incomplete && !dismissed && !saved;

    /** Manual close — persists (never re-nags); NO call, NO event. */
    const dismiss = (): void => {
        try {
            window.localStorage.setItem(DISMISSAL_KEY, 'true');
        } catch {
            // Blocked storage — the dialog re-shows next load (graceful).
        }
        setDismissed(true);
    };

    // Escape dismisses (the guidance is never a gate — the same dismissal
    // doctrine as ConfirmPopup: Escape, no call, no event).
    useEffect(() => {
        if (!open) {
            return;
        }
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                dismiss();
            }
        };
        document.addEventListener('keydown', onKeyDown);
        return () => {
            document.removeEventListener('keydown', onKeyDown);
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [open]);

    if (!open) {
        return null;
    }

    const save = async (event: React.FormEvent): Promise<void> => {
        event.preventDefault();
        if (saving) {
            return;
        }
        setSaving(true);
        const result = await performActionDetailed(
            '/api/settings/project_dir',
            { method: 'PUT', body: JSON.stringify({ value: value.trim() }) },
            'Could not save the project directory ({status}).',
        );
        setSaving(false);
        if (result.ok) {
            // The guidance is satisfied: close locally + reload (the board
            // re-resolves — the config_changed SSE frame also schedules a
            // debounced reload; the NewBriefDialog double-reload pattern).
            // The dismissal flag stays UNSET (manual close only).
            setSaved(true);
            router.reload();
            return;
        }
        // Failure: the dialog stays open with the typed value for correction
        // (the inline error + the shared toast channel both carry the reason).
        setError(result.message ?? 'The project directory could not be saved.');
    };

    return (
        <div
            data-testid="essential-setup-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="essential-setup-heading"
            aria-describedby="essential-setup-description"
            onClick={dismiss}
            className="fixed inset-0 z-40 flex items-center justify-center bg-black/40 p-4"
        >
            <form
                onSubmit={(event) => void save(event)}
                onClick={(event) => event.stopPropagation()}
                className={`${CARD_FLOATING_CLASSES} w-full max-w-md space-y-3 p-4`}
            >
                <div>
                    <h2 id="essential-setup-heading" className="text-base font-semibold">
                        Set your project directory
                    </h2>
                    <p id="essential-setup-description" className="mt-1 text-sm text-zinc-500 dark:text-zinc-400">
                        Ticket creation and some settings need the project directory before they can be used — the board
                        stays fully browsable until then. Set it now, or later in Settings.
                    </p>
                </div>
                <TextInput
                    type="text"
                    value={value}
                    onChange={(event) => {
                        setValue(event.target.value);
                        setError(null);
                    }}
                    placeholder="/absolute/path/to/your/project"
                    aria-label="Project directory"
                    data-testid="essential-setup-project-dir"
                    invalid={error !== null}
                    error={error ?? undefined}
                    errorTestId="essential-setup-error"
                    autoFocus
                    required
                    className="w-full"
                />
                <div className="flex justify-end gap-2">
                    <Button variant="ghost" onClick={dismiss} data-testid="essential-setup-later">
                        Later
                    </Button>
                    <Button
                        variant="primary"
                        type="submit"
                        disabled={value.trim() === ''}
                        pending={saving}
                        pendingLabel="Saving…"
                        data-testid="essential-setup-save"
                    >
                        Save project directory
                    </Button>
                </div>
            </form>
        </div>
    );
}
