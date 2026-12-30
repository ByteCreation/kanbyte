import { useState } from 'react';

import { Button } from '../ui/Button';
import { FolderIcon } from './icons';

// The directory-picker affordance (enforce-config-dependencies Batch F): the
// folder-icon button beside the project_dir inputs — BOTH of them (the
// guidance dialog + the Project section row; the owner's two briefs confirm
// the scope, and EVERY project_dir input current AND future inherits it).
// The click fires ONE blocking POST /api/settings/pick-folder — the SERVER
// spawns the platform's native OS directory dialog (browser-first is NOT
// POSSIBLE — design.md §Batch F records the tried-then-rejected verdict) and
// returns the chosen ABSOLUTE path. The path POPULATES the input (the owner
// still presses Save — populate, NOT auto-save); CANCEL is graceful (no
// error — the owner cancelled deliberately); a missing/failing picker or an
// expired server-side bound degrades to a gentle inline message (the manual
// input stays fully available — "the picker is a convenience, never the only
// door").
//
// PLACEMENT (decision 21 — TextInput has no adornment slot): the CALLER owns
// the layout — the dialog absolutely positions the button inside the input's
// right edge (a relative wrapper + the input's pr-10); the settings row
// renders it ADJACENT (the model-picker precedent, the flex row's items-
// center). The component owns the button + the pending state + the graceful
// message, never the geometry.

/** The endpoint's wire shape (all 200 — the graceful doctrine; the handler
 *  maps `infra::picker::outcome_json` verbatim). */
interface PickerBody {
    outcome: 'selected' | 'cancelled' | 'unavailable' | 'timed_out';
    path?: string;
    message?: string;
}

/** The network/HTTP-failure fallback (the endpoint itself never 5xx's — the
 *  ladder degrades gracefully server-side). */
const UNAVAILABLE_FALLBACK = 'The directory picker is unavailable — type the path manually.';

interface Props {
    /** The chosen absolute path — the parent populates the input. */
    onPicked: (path: string) => void;
    /** The accessible name + title (pinned: "Select project directory…"). */
    label?: string;
    /** The caller's layout (the dialog's absolute-placement classes). */
    className?: string;
    /** The message's test id (unique per surface when both render). */
    messageTestId?: string;
}

export function DirectoryPickerButton({
    onPicked,
    label = 'Select project directory…',
    className = '',
    messageTestId = 'directory-picker-message',
}: Props) {
    const [pending, setPending] = useState(false);
    const [message, setMessage] = useState<string | null>(null);

    const pick = async (): Promise<void> => {
        if (pending) {
            return;
        }
        setPending(true);
        setMessage(null);
        try {
            // Plain fetch (the flush-cache precedent — the API group is
            // CSRF-exempt; no bearer ⇒ the HumanUi channel).
            const response = await fetch('/api/settings/pick-folder', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
            });
            const body = (await response.json().catch(() => null)) as PickerBody | null;
            if (body === null || !response.ok) {
                setMessage(UNAVAILABLE_FALLBACK);
            } else if (body.outcome === 'selected' && typeof body.path === 'string') {
                onPicked(body.path);
            } else if (body.outcome === 'cancelled') {
                // Deliberate — no message; the input stays unchanged.
            } else {
                setMessage(body.message ?? UNAVAILABLE_FALLBACK);
            }
        } catch {
            setMessage(UNAVAILABLE_FALLBACK);
        } finally {
            setPending(false);
        }
    };

    return (
        <>
            <Button
                variant="ghost"
                icon={<FolderIcon />}
                onClick={() => void pick()}
                pending={pending}
                aria-label={label}
                title={label}
                data-testid="directory-picker-button"
                className={className}
            />
            {message !== null && (
                <span data-testid={messageTestId} className="mt-1 block text-xs font-medium text-warning-text">
                    {message}
                </span>
            )}
        </>
    );
}
