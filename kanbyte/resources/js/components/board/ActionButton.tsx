import { router } from '@inertiajs/react';
import { useState } from 'react';

import { performAction } from '../../lib/boardActions';
import { Button } from '../ui/Button';
import type { ButtonVariant } from '../ui/Button';

// A direct-action control button (Phase F-2): one click → one parity-endpoint
// call → board reload on success. No input dialog (those are PromptDialog);
// this is for the endpoint calls that need no text: green light, create spec,
// create tasks, go.
//
// Error surfacing: failures (409/422/401/403/network) report through the
// shared toast channel (lib/boardActions) — the button just re-enables. The
// API stays the source of truth: the button never pre-validates the call.
//
// Design system (establish-design-system-and-ui-consistency D1): the
// behavioural wrapper KEEPS its behaviour (one click → parity endpoint →
// reload — the thin-client decision 9) and renders through the Button
// primitive; its tone maps onto the variant system (green → success, red →
// destructive, default → secondary).

type Tone = 'default' | 'green' | 'red';

const TONE_VARIANT: Record<Tone, ButtonVariant> = {
    default: 'secondary',
    green: 'success',
    red: 'destructive',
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
        <Button
            variant={TONE_VARIANT[tone]}
            size="sm"
            pending={pending}
            pendingLabel={pendingLabel}
            title={title ?? label}
            onClick={run}
        >
            {label}
        </Button>
    );
}
