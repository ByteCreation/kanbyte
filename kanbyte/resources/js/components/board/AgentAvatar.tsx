import type { ComponentType } from 'react';

import type { AgentRegistryEntry } from '../../types/board';
import { AgentIcon, CheckIcon, ClockIcon, PencilIcon, PlusIcon, WarningIcon } from './icons';

// The assigned-agent avatar (board-ui R2).
//
// GAP G4 CLOSED (add-agent-registry D6): the avatar resolves the agent's
// icon from the registry by `assigned_agent` name — the board payload carries
// the registry map (`agents` prop, single fetch, no N+1). The registry's icon
// contract is a glyph key OR an image URL: an http(s) URL renders as an
// image; a known glyph key renders its glyph; an unknown glyph key keeps the
// documented initials fallback. With no agent identity — or no registry entry
// / no icon — the avatar stays the documented fallback: deterministic initials
// from the name (todo rows), or the neutral placeholder glyph (card level,
// unassigned). Same input → same avatar, no randomness.

interface Props {
    /** The agent's identity string, or null when nothing is assigned. */
    agent: string | null;
    /** The agent registry (the board/settings page's `agents` prop): the
     * icon source resolved by name. Optional — without it the avatar keeps
     * the initials fallback. */
    agents?: AgentRegistryEntry[];
    className?: string;
}

/** The glyph vocabulary: known glyph keys → inline icons. The key set is
 * client-owned (the registry stores any non-whitespace glyph key); an unknown
 * key keeps the documented initials fallback. */
const GLYPHS: Record<string, ComponentType<{ className?: string }>> = {
    agent: AgentIcon,
    check: CheckIcon,
    pencil: PencilIcon,
    clock: ClockIcon,
    warning: WarningIcon,
    plus: PlusIcon,
};

function initials(agent: string): string {
    const parts = agent
        .split(/[\s_.-]+/)
        .filter((part) => part.length > 0)
        .map((part) => part[0])
        .slice(0, 2);
    return parts.join('').toUpperCase();
}

function isImageUrl(icon: string): boolean {
    return icon.startsWith('http://') || icon.startsWith('https://');
}

export function AgentAvatar({ agent, agents, className = 'h-6 w-6 text-[10px]' }: Props) {
    if (agent === null || agent.trim() === '') {
        return (
            <span
                title="Assigned agent — avatar source pending (gap G4)"
                className={`inline-flex items-center justify-center rounded-full bg-zinc-200 text-zinc-500 dark:bg-zinc-700 dark:text-zinc-400 ${className}`}
            >
                <AgentIcon className="h-3 w-3" />
            </span>
        );
    }

    // The registry lookup by name (D6): the entry's icon, when the name
    // matches an entry that carries one. Unknown/missing names keep the
    // documented fallback (todo `assigned_agent` stays FREE-FORM — D5).
    const icon = agents?.find((entry) => entry.name === agent)?.icon ?? null;

    if (icon !== null && isImageUrl(icon)) {
        return (
            <span title={agent} className={`inline-flex overflow-hidden rounded-full ${className}`}>
                <img src={icon} alt={agent} className="h-full w-full object-cover" />
            </span>
        );
    }

    const glyph = icon !== null ? GLYPHS[icon] : undefined;
    if (glyph !== undefined) {
        const Glyph = glyph;
        return (
            <span
                title={agent}
                className={`inline-flex items-center justify-center rounded-full bg-zinc-700 text-white dark:bg-zinc-300 dark:text-zinc-900 ${className}`}
            >
                <Glyph className="h-3 w-3" />
            </span>
        );
    }

    return (
        <span
            title={agent}
            className={`inline-flex items-center justify-center rounded-full bg-zinc-700 font-semibold text-white dark:bg-zinc-300 dark:text-zinc-900 ${className}`}
        >
            {initials(agent)}
        </span>
    );
}
