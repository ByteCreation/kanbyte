import { Link } from '@inertiajs/react';

// The agent-generated tag filter (board-ui R1; task 6.1).
//
// Mechanism (documented): the filter is a QUERY PARAM (`/?tag=…`) applied
// server-side — the page handler filters through the same `TicketService::
// board(tag)` call `GET /api/board?tag=` uses (exact-tag semantics, the
// parity endpoint's filter surface). Client-side filtering would duplicate
// that logic and diverge from the API; a query param also survives the SSE
// `router.reload()` (the current URL is the filter state). The chips list
// the FULL vocabulary (the handler computes it unfiltered), so filtering
// never hides a tag from the filter itself.

interface Props {
    tags: string[];
    activeTag: string | null;
}

function chipClass(active: boolean): string {
    return [
        'rounded-full border px-2.5 py-0.5 text-xs transition-colors',
        active
            ? 'border-zinc-900 bg-zinc-900 text-white dark:border-zinc-100 dark:bg-zinc-100 dark:text-zinc-900'
            : 'border-zinc-300 text-zinc-600 hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800',
    ].join(' ');
}

export function TagFilter({ tags, activeTag }: Props) {
    return (
        <nav aria-label="Tag filter" className="flex flex-wrap items-center gap-1.5">
            <Link href="/" className={chipClass(activeTag === null)} preserveScroll>
                All
            </Link>
            {tags.map((tag) => (
                <Link
                    key={tag}
                    href={`/?tag=${encodeURIComponent(tag)}`}
                    className={chipClass(activeTag === tag)}
                    preserveScroll
                >
                    {tag}
                </Link>
            ))}
        </nav>
    );
}
