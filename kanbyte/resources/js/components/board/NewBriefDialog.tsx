import { useState } from 'react';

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

interface Props {
    /** Called after a successful creation (the page reloads the board). */
    onCreated: () => void;
}

function errorFrom(body: unknown, status: number): string {
    if (body !== null && typeof body === 'object') {
        const record = body as Record<string, unknown>;
        if (typeof record['message'] === 'string') {
            return record['message'];
        }
        const errors = record['errors'];
        if (errors !== null && typeof errors === 'object') {
            const first = Object.values(errors as Record<string, unknown>).find(
                (messages) => Array.isArray(messages) && messages.length > 0,
            );
            if (first !== undefined) {
                return String((first as unknown[])[0]);
            }
        }
    }
    return `Ticket creation failed (${status}).`;
}

export function NewBriefDialog({ onCreated }: Props) {
    const [open, setOpen] = useState(false);
    const [title, setTitle] = useState('');
    const [description, setDescription] = useState('');
    const [error, setError] = useState<string | null>(null);
    const [submitting, setSubmitting] = useState(false);

    const submit = async (event: React.FormEvent) => {
        event.preventDefault();
        setSubmitting(true);
        setError(null);
        try {
            const response = await fetch('/api/tickets', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                body: JSON.stringify({ title, description }),
            });
            if (!response.ok) {
                throw new Error(errorFrom(await response.json().catch(() => null), response.status));
            }
            setOpen(false);
            setTitle('');
            setDescription('');
            onCreated();
        } catch (err) {
            setError(err instanceof Error ? err.message : 'Ticket creation failed.');
        } finally {
            setSubmitting(false);
        }
    };

    return (
        <div className="relative">
            <button
                type="button"
                onClick={() => setOpen((value) => !value)}
                aria-expanded={open}
                className="inline-flex items-center gap-1.5 rounded bg-zinc-900 px-3 py-1.5 text-xs font-medium text-white hover:bg-zinc-700 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
            >
                <PlusIcon className="h-3.5 w-3.5" />
                New Brief
            </button>

            {open && (
                <form
                    onSubmit={submit}
                    className="absolute right-0 z-20 mt-1 w-80 space-y-2 rounded-lg border border-zinc-200 bg-white p-3 shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
                >
                    <p className="text-xs font-medium text-zinc-700 dark:text-zinc-200">Open a new Brief</p>
                    <input
                        type="text"
                        value={title}
                        onChange={(event) => setTitle(event.target.value)}
                        placeholder="Title"
                        required
                        maxLength={255}
                        className="w-full rounded border border-zinc-300 px-2 py-1.5 text-xs dark:border-zinc-700 dark:bg-zinc-800"
                    />
                    <textarea
                        value={description}
                        onChange={(event) => setDescription(event.target.value)}
                        placeholder="Description"
                        required
                        rows={3}
                        className="w-full rounded border border-zinc-300 px-2 py-1.5 text-xs dark:border-zinc-700 dark:bg-zinc-800"
                    />
                    {error !== null && <p className="text-xs text-red-600 dark:text-red-400">{error}</p>}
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
                            disabled={submitting || title.trim() === '' || description.trim() === ''}
                            className="rounded bg-zinc-900 px-2.5 py-1 text-xs font-medium text-white disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900"
                        >
                            {submitting ? 'Creating…' : 'Create Brief'}
                        </button>
                    </div>
                </form>
            )}
        </div>
    );
}
