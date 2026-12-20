import { router } from '@inertiajs/react';
import { useState } from 'react';

import { performAction } from '../../lib/boardActions';

// A direct-action control button (Phase F-2): one click → one parity-endpoint
// call → board reload on success. No input dialog (those are PromptDialog);
// this is for the endpoint calls that need no text: green light, create spec,
// create tasks, go.
//
// Error surfacing: failures (409/422/401/403/network) report through the
// shared toast channel (lib/boardActions) — the button just re-enables. The
// API stays the source of truth: the button never pre-validates the call.

type Tone = 'default' | 'green' | 'red';

const TONE_CLASSES: Record<Tone, string> = {
    default:
        'border-zinc-300 text-zinc-700 hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-200 dark:hover:bg-zinc-800',
    green: 'border-green-600 text-green-700 hover:bg-green-50 dark:border-green-500 dark:text-green-400 dark:hover:bg-green-950',
    red: 'border-red-300 text-red-600 hover:bg-red-50 dark:border-red-800 dark:text-red-400 dark:hover:bg-red-950',
};

interface Props {
    label: string;
    /** The parity endpoint (relative URL — decision 12). */
    endpoint: string;
    method?: 'POST' | 'DELETE';
    tone?: Tone;
    /** What the button reads while its request is in flight. */
    pendingLabel?: string;
    /** Tooltip/accessible description override. */
    title?: string;
    /** Defaults to a board reload (the server is the source of truth). */
    onDone?: () => void;
}

export function ActionButton({
    label,
    endpoint,
    method = 'POST',
    tone = 'default',
    pendingLabel,
    title,
    onDone,
}: Props) {
    const [pending, setPending] = useState(false);

    const run = async () => {
        if (pending) {
            return;
        }
        setPending(true);
        const ok = await performAction(endpoint, { method });
        setPending(false);
        if (ok) {
            if (onDone !== undefined) {
                onDone();
            } else {
                router.reload();
            }
        }
    };

    return (
        <button
            type="button"
            onClick={run}
            disabled={pending}
            title={title ?? label}
            className={`inline-flex items-center gap-1 rounded border px-2 py-1 text-xs font-medium disabled:opacity-50 ${TONE_CLASSES[tone]}`}
        >
            {pending && pendingLabel !== undefined ? pendingLabel : label}
        </button>
    );
}
