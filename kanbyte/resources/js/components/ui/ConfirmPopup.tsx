import { useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';

import { Button } from './Button';
import type { ButtonSize } from './Button';
import { CARD_FLOATING_CLASSES } from './Card';

// The unified destructive-confirmation pattern (establish-design-system-
// and-ui-consistency D3): ONE ConfirmPopup replaces the THREE historical
// confirmation forms — the board red-X popup (DeleteControl), the Settings
// DestructiveConfirm (Restore default, Clear override), and the AgentRemove
// inline two-step (the outlier — now a dialog, the owner's "warning dialogs
// when clicked").
//
// Content contract (the binding doctrine, refine-settings-ux-and-prompt-
// variables item 2): heading (what will be destroyed) + description (the
// no-undo / fallback story) + Cancel + the destructive (solid red) confirm.
// DISMISSAL — Cancel, outside click, or Escape — makes NO call and emits NO
// event (the endpoint takes the CONFIRMED action only). Confirming runs
// `onConfirm`: a true return closes the popup (the caller reloads); false
// means the caller's performAction already toasted the reason and the popup
// STAYS OPEN for correction.
//
// The trigger is the destructive TRIGGER treatment (red — Button `danger`;
// the LABELLED trigger adds a local border so it reads as a BUTTON — D2's
// button-shape ruling); the confirm is the solid danger fill (Button
// `destructive`) — one red scale (D3). Positioning stays with the caller
// (popupClassName — DeleteControl keeps its board-anchored upward placement).

const DEFAULT_POPUP_POSITION = 'absolute right-0 top-full z-20 mt-1 w-72';

/** The LABELLED trigger's button shape (refine-settings-discoverability
 *  item 2 — D2 + the R1 correction): the ghost-danger Button alone reads as
 *  a TEXT LINK — DANGER_GHOST is borderless, and `variant="secondary" danger`
 *  is a NO-OP (Button collapses ghost AND secondary into DANGER_GHOST when
 *  `danger`). The explicit border gives the trigger a BUTTON shape in the
 *  app's outline vocabulary (the secondary / toast `danger-border` family),
 *  keeping the red signal (text + soft hover) legible in BOTH themes.
 *  CONDITIONAL on labelled mode — the icon-mode trigger (the board red-X)
 *  stays the compact icon (a distinct mode, per the D2 scope ruling). */
const LABELLED_TRIGGER_SHAPE = 'border border-danger-border';

interface Props {
    /** The trigger (opens the popup): text label or icon. */
    triggerTestId?: string;
    triggerLabel?: string;
    triggerTitle?: string;
    /** Icon-mode trigger (the board red-X) — pairs with triggerAriaLabel. */
    triggerIcon?: ReactNode;
    triggerAriaLabel?: string;
    triggerSize?: ButtonSize;
    /** The popup's test id (the pinned locator) + positioning. */
    popupTestId?: string;
    popupClassName?: string;
    /** The CONFIRM button's test id (the AgentRemove pin sits on the button
     *  itself, not the popup container). */
    confirmTestId?: string;
    /** Heading — what will be destroyed. */
    heading: string;
    /** Description — the no-undo / fallback story. */
    description: string;
    confirmLabel: string;
    /** What the confirm reads while its request is in flight. */
    pendingLabel: string;
    pending: boolean;
    /** The destructive action — true closes the popup; false keeps it open. */
    onConfirm: () => Promise<boolean>;
}

export function ConfirmPopup({
    triggerTestId,
    triggerLabel,
    triggerTitle,
    triggerIcon,
    triggerAriaLabel,
    triggerSize = 'sm',
    popupTestId,
    popupClassName,
    confirmTestId,
    heading,
    description,
    confirmLabel,
    pendingLabel,
    pending,
    onConfirm,
}: Props) {
    const [open, setOpen] = useState(false);
    const container = useRef<HTMLDivElement>(null);

    // Dismissal (outside click / Escape) — NO call, NO event (the doctrine).
    useEffect(() => {
        if (!open) {
            return;
        }
        const onPointerDown = (event: MouseEvent) => {
            if (!container.current?.contains(event.target as Node)) {
                setOpen(false);
            }
        };
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                setOpen(false);
            }
        };
        document.addEventListener('mousedown', onPointerDown);
        document.addEventListener('keydown', onKeyDown);
        return () => {
            document.removeEventListener('mousedown', onPointerDown);
            document.removeEventListener('keydown', onKeyDown);
        };
    }, [open]);

    const confirm = async () => {
        if (pending) {
            return;
        }
        const ok = await onConfirm();
        if (ok) {
            setOpen(false);
        }
    };

    return (
        <div className="relative" ref={container}>
            <Button
                variant="ghost"
                danger
                size={triggerSize}
                icon={triggerIcon}
                className={triggerIcon === undefined ? LABELLED_TRIGGER_SHAPE : undefined}
                aria-expanded={open}
                aria-label={triggerAriaLabel}
                title={triggerTitle}
                data-testid={triggerTestId}
                onClick={() => setOpen((value) => !value)}
            >
                {triggerLabel}
            </Button>

            {open && (
                <div
                    data-testid={popupTestId}
                    className={`${CARD_FLOATING_CLASSES} ${popupClassName ?? DEFAULT_POPUP_POSITION} space-y-2 p-3`}
                >
                    <p className="text-xs font-medium text-zinc-700 dark:text-zinc-200">{heading}</p>
                    <p className="text-[11px] text-zinc-500 dark:text-zinc-400">{description}</p>
                    <div className="flex justify-end gap-2">
                        <Button variant="ghost" size="sm" onClick={() => setOpen(false)}>
                            Cancel
                        </Button>
                        <Button
                            variant="destructive"
                            size="sm"
                            pending={pending}
                            pendingLabel={pendingLabel}
                            data-testid={confirmTestId}
                            onClick={() => void confirm()}
                        >
                            {confirmLabel}
                        </Button>
                    </div>
                </div>
            )}
        </div>
    );
}
