import { router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { performAction } from '../../lib/boardActions';

// The typed-prompt control (Phase F-2): a trigger button + a small popup
// form posting ONE text field to a parity endpoint. One component, the
// board's three text-input controls:
//
//   - Update   → POST /api/tickets/{ref}/update-prompt   (body {message})
//   - Brief    → POST /api/tickets/{ref}/brief-restart   (body {learnings})
//   - Review   → POST /api/tickets/{ref}/review-prompt   (body {message})
//
// On success the popup closes and the board reloads; on failure the API's
// message surfaces through the shared toast channel and the popup STAYS open
// (the user can correct and retry). Thin client (decision 9): the popup
// collects text only — the endpoint decides whether the ticket is actionable.

interface Props {
    /** The trigger button's label ("Update", "Brief", "Review"). */
    label: string;
    /** The popup's heading — the channel's purpose. */
    heading: string;
    placeholder: string;
    /** The parity endpoint the text posts to (relative URL). */
    endpoint: string;
    /** The endpoint's text field name ("message" | "learnings"). */
    bodyKey: string;
    submitLabel: string;
    /** Trigger styling override (the Review link reads as a link). */
    triggerClassName?: string;
}

export function PromptDialog({ label, heading, placeholder, endpoint, bodyKey, submitLabel, triggerClassName }: Props) {
    const [open, setOpen] = useState(false);
    const [text, setText] = useState('');
    const [submitting, setSubmitting] = useState(false);
    const container = useRef<HTMLDivElement>(null);

    // Close on outside click or Escape (the HistoryDropdown pattern).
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

    const submit = async (event: React.FormEvent) => {
        event.preventDefault();
        if (submitting) {
            return;
        }
        setSubmitting(true);
        const ok = await performAction(endpoint, {
            method: 'POST',
            body: JSON.stringify({ [bodyKey]: text }),
        });
        setSubmitting(false);
        if (ok) {
            setOpen(false);
            setText('');
            router.reload();
        }
        // Failure: the toast channel already reported the API's message —
        // the popup stays open with the typed text intact.
    };

    return (
        <div className="relative" ref={container}>
            <button
                type="button"
                onClick={() => setOpen((value) => !value)}
                aria-expanded={open}
                className={
                    triggerClassName ??
                    'inline-flex items-center rounded border border-zinc-300 px-2 py-1 text-xs font-medium text-zinc-700 hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-200 dark:hover:bg-zinc-800'
                }
            >
                {label}
            </button>

            {open && (
                <form
                    onSubmit={submit}
                    className="absolute right-0 z-20 mt-1 w-72 space-y-2 rounded-lg border border-zinc-200 bg-white p-3 shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
                >
                    <p className="text-xs font-medium text-zinc-700 dark:text-zinc-200">{heading}</p>
                    <textarea
                        value={text}
                        onChange={(event) => setText(event.target.value)}
                        placeholder={placeholder}
                        required
                        rows={4}
                        className="w-full rounded border border-zinc-300 px-2 py-1.5 text-xs dark:border-zinc-700 dark:bg-zinc-800"
                    />
                    <div className="flex justify-end gap-2">
                        <button
                            type="button"
                            onClick={() => setOpen(false)}
                            className="rounded px-2 py-1 text-xs text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            disabled={submitting || text.trim() === ''}
                            className="rounded bg-zinc-900 px-2.5 py-1 text-xs font-medium text-white disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900"
                        >
                            {submitting ? 'Sending…' : submitLabel}
                        </button>
                    </div>
                </form>
            )}
        </div>
    );
}
