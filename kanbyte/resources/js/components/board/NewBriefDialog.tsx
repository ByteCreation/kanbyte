import { useState } from 'react';

import { performAction } from '../../lib/boardActions';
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

interface Props {
    /** Called after a successful creation (the page reloads the board). */
    onCreated: () => void;
}

export function NewBriefDialog({ onCreated }: Props) {
    const [open, setOpen] = useState(false);
    const [title, setTitle] = useState('');
    const [description, setDescription] = useState('');
    const [submitting, setSubmitting] = useState(false);

    const submit = async (event: React.FormEvent) => {
        event.preventDefault();
        if (submitting) {
            return;
        }
        setSubmitting(true);
        const ok = await performAction(
            '/api/tickets',
            {
                method: 'POST',
                body: JSON.stringify({ title, description }),
            },
            'Ticket creation failed ({status}).',
        );
        setSubmitting(false);
        if (ok) {
            setOpen(false);
            setTitle('');
            setDescription('');
            onCreated();
        }
        // Failure: the toast channel already reported the API's message —
        // the dialog stays open with the typed text intact.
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
