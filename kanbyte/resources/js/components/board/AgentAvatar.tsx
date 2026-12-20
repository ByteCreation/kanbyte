import { AgentIcon } from './icons';

// The assigned-agent avatar (board-ui R2).
//
// GAP G4 FALLBACK (documented): the data model carries no avatar/identity
// source for agents — `assigned_agent` is a plain name string on todos, and
// there is no read surface for a ticket's owning agent. Until G4 provides a
// real avatar source, the avatar is derived deterministically from the
// agent's name (initials circle); with no agent identity it renders a
// neutral placeholder glyph. Same input → same avatar, no randomness.

interface Props {
    /** The agent's identity string, or null when nothing is assigned. */
    agent: string | null;
    className?: string;
}

function initials(agent: string): string {
    const parts = agent
        .split(/[\s_.-]+/)
        .filter((part) => part.length > 0)
        .map((part) => part[0])
        .slice(0, 2);
    return parts.join('').toUpperCase();
}

export function AgentAvatar({ agent, className = 'h-6 w-6 text-[10px]' }: Props) {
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

    return (
        <span
            title={agent}
            className={`inline-flex items-center justify-center rounded-full bg-zinc-700 font-semibold text-white dark:bg-zinc-300 dark:text-zinc-900 ${className}`}
        >
            {initials(agent)}
        </span>
    );
}
