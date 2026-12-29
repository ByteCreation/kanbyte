import { useState } from 'react';
import { Link } from '@inertiajs/react';

import { performActionDetailed } from '../../lib/boardActions';
import type { PrerequisiteRef } from '../../lib/boardActions';
import { Button } from '../ui/Button';
import { CARD_FLOATING_CLASSES } from '../ui/Card';
import { TextArea } from '../ui/TextArea';
import { TextInput } from '../ui/TextInput';
import { PlusIcon } from './icons';

// The minimal "New Brief" creation affordance (Phase F-1; ticket-lifecycle
// R1: the Web UI SHALL create a ticket, including its opening Brief).
//
// Decision (documented): the board is human-usable end-to-end only if a
// human can open a chain, so the affordance posts the opening Brief through
// the PARITY endpoint `POST /api/tickets` (design decision 9 — no UI-only
// state; no bearer token ⇒ the HumanUi channel, tickets:write). The API
// group is CSRF-exempt (the CSRF middleware lives on the web group only),
// so a plain fetch is the right call here — Inertia `<Form>` is for web
// routes.
//
// Scope: title + description only (the endpoint's required fields). Tags
// stay agent-generated (ticket-lifecycle R3), and references/dependencies
// have no ticket-level schema columns; F-2 may extend the form. On success
// the board reloads (the TicketCreated event also arrives over SSE — the
// explicit reload just makes the feedback immediate).
//
// Phase F-2: errors surface through the shared toast channel
// (lib/boardActions) — the same surface every other control uses (one
// consistent pattern); the dialog stays open with the typed text on failure.
//
// Enforce-config-dependencies (the ticket-creation gate): a config-prerequisite
// refusal (422 + the structured `prerequisite` body) ALSO sign-posts INLINE in
// the dialog — the actionable message + a real link to the prerequisite's
// settings section (the OBSERVABLE: the block + the sign-post; browsing stays
// free). Error-on-attempt is the settled shape: the trigger stays enabled (a
// disabled button cannot carry a clickable link) and the backend enforces
// regardless — the dialog never pre-judges the server's state.

interface Props {
    /** Called after a successful creation (the page reloads the board). */
    onCreated: () => void;
}

/** The group name's deep-link slug ('Agent runtime' → 'agent-runtime') —
 *  the settings page's own slug form. */
function sectionSlug(group: string): string {
    return group.toLowerCase().replace(/\s+/g, '-');
}

export function NewBriefDialog({ onCreated }: Props) {
    const [open, setOpen] = useState(false);
    const [title, setTitle] = useState('');
    const [description, setDescription] = useState('');
    const [submitting, setSubmitting] = useState(false);
    const [refusal, setRefusal] = useState<{ message: string; prerequisite?: PrerequisiteRef } | null>(null);

    const submit = async (event: React.FormEvent) => {
        event.preventDefault();
        if (submitting) {
            return;
        }
        setSubmitting(true);
        setRefusal(null);
        const result = await performActionDetailed(
            '/api/tickets',
            {
                method: 'POST',
                body: JSON.stringify({ title, description }),
            },
            'Ticket creation failed ({status}).',
        );
        setSubmitting(false);
        if (result.ok) {
            setOpen(false);
            setTitle('');
            setDescription('');
            onCreated();
            return;
        }
        // Failure: the toast channel already reported the API's message —
        // the dialog stays open with the typed text intact. A config-
        // prerequisite refusal ALSO sign-posts inline (message + the link to
        // the section where the prerequisite is set).
        if (result.prerequisite !== undefined) {
            setRefusal({
                message: result.message ?? 'Essential config is incomplete.',
                prerequisite: result.prerequisite,
            });
        }
    };

    return (
        <div className="relative">
            {/* The board's primary CTA (D5): the New Brief trigger renders in
                the PRIMARY colour — the chain-opening affordance. The icon
                rides as a child (the header-order pin matches the button's
                "New Brief" text). */}
            <Button variant="primary" onClick={() => setOpen((value) => !value)} aria-expanded={open}>
                <PlusIcon className="h-3.5 w-3.5" />
                New Brief
            </Button>

            {open && (
                <form
                    onSubmit={submit}
                    className={`${CARD_FLOATING_CLASSES} absolute left-0 z-20 mt-1 w-80 space-y-2 p-3`}
                >
                    <p className="text-xs font-medium text-zinc-700 dark:text-zinc-200">Open a new Brief</p>
                    <TextInput
                        type="text"
                        value={title}
                        onChange={(event) => setTitle(event.target.value)}
                        placeholder="Title"
                        required
                        maxLength={255}
                        className="w-full"
                    />
                    <TextArea
                        value={description}
                        onChange={(event) => setDescription(event.target.value)}
                        placeholder="Description"
                        required
                        rows={3}
                        className="w-full"
                    />
                    {refusal !== null && (
                        <div
                            data-testid="new-brief-config-refusal"
                            className="rounded border border-danger-border bg-danger-soft p-2 text-xs text-danger-text"
                        >
                            <p>{refusal.message}</p>
                            {refusal.prerequisite !== undefined && (
                                <Link
                                    href={`/settings?section=${sectionSlug(refusal.prerequisite.section)}`}
                                    className="mt-1 inline-block font-medium underline underline-offset-2"
                                    data-testid="new-brief-config-refusal-link"
                                >
                                    Set {refusal.prerequisite.label}
                                </Link>
                            )}
                        </div>
                    )}
                    <div className="flex justify-end gap-2">
                        <Button variant="ghost" size="sm" onClick={() => setOpen(false)}>
                            Cancel
                        </Button>
                        <Button
                            variant="primary"
                            type="submit"
                            disabled={title.trim() === '' || description.trim() === ''}
                            pending={submitting}
                            pendingLabel="Creating…"
                        >
                            Create Brief
                        </Button>
                    </div>
                </form>
            )}
        </div>
    );
}
