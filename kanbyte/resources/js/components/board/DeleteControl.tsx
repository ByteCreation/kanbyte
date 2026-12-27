import { router } from '@inertiajs/react';
import { useState } from 'react';

import { performAction } from '../../lib/boardActions';
import { ConfirmPopup } from '../ui/ConfirmPopup';
import { XIcon } from './icons';

// The red X delete control (Phase F-2; board-ui R3; ticket-lifecycle R4):
// deletes ONLY after a confirmation popup. Dismissing the popup (Cancel,
// outside click, Escape) makes NO call and emits NO event — the endpoint
// takes the CONFIRMED action only (parity matrix, Red X row). Confirming
// calls `DELETE /api/tickets/{reference}` (soft delete — agents restore via
// the restore endpoint); failures surface through the shared toast channel.
//
// Design system (establish-design-system-and-ui-consistency D3): the popup
// adopts the ONE ConfirmPopup pattern (the historical board popup was one of
// the THREE confirmation forms unified); the trigger is the destructive
// TRIGGER treatment (red icon/ghost) and the confirm the solid danger fill —
// one red scale. DeleteControl keeps its board-anchored positioning (the
// popup opens UPWARD from the card footer — bottom-7 right-0).

interface Props {
    reference: string;
}

export function DeleteControl({ reference }: Props) {
    const [deleting, setDeleting] = useState(false);

    const confirm = async (): Promise<boolean> => {
        if (deleting) {
            return false;
        }
        setDeleting(true);
        const ok = await performAction(`/api/tickets/${encodeURIComponent(reference)}`, { method: 'DELETE' });
        setDeleting(false);
        if (ok) {
            router.reload();
        }
        return ok;
    };

    return (
        <ConfirmPopup
            triggerTestId={`delete-${reference}`}
            triggerIcon={<XIcon className="h-3.5 w-3.5" />}
            triggerAriaLabel={`Delete ${reference}`}
            triggerTitle={`Delete ${reference}`}
            triggerSize="sm"
            popupClassName="absolute bottom-7 right-0 z-20 w-64"
            heading={`Soft-delete ${reference}?`}
            description="The ticket leaves the board. Soft delete — it is never destroyed, and agents can restore it."
            confirmLabel="Delete"
            pendingLabel="Deleting…"
            pending={deleting}
            onConfirm={confirm}
        />
    );
}
