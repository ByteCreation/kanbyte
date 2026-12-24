#!/usr/bin/env node
// Test-infrastructure seeding for the Playwright suite (Phase G4).
//
// WHY THIS EXISTS: todos are agent-minted — there is NO API create-todo path
// (docs/AGENT_API.md), so the todo-popup click-throughs and the stall badge
// (which reads supervisor rows) cannot be driven through the UI alone. This
// script seeds the throwaway E2E database DIRECTLY (the same repository-level
// seeding pattern tests/contract.rs uses for its pre-state fixtures). It is
// fixture tooling, NOT a mocked backend: the app under test is the real
// binary against a real SQLite database with real services.
//
// Usage:
//   node e2e/seed.mjs todos --ticket <REF> [--stage tasks] [--count N]
//        [--status <status>] [--agent <name>] [--lineage <todo-id>]
//   node e2e/seed.mjs dependency --blocked <todo-id> --target-kind todo|ticket
//        --target <todo-id|REF>
//   node e2e/seed.mjs run --ticket <REF> [--run-status stalled] [--role task_executor]
//
//   `todos`      creates one artifact for the ticket's STAGE (if none exists)
//                and N todos on it (`--stage` defaults to tasks; the unique
//                index is per ticket+stage — one artifact per stage). Statuses
//                cycle through the given --status list (repeatable).
//   `dependency` creates a todo→todo / todo→ticket gating edge (the card's
//                reference/dependencies element renders these).
//   `run`        creates an agent_runs row for the ticket (the stall badge reads
//                runs marked stalled through the supervisor service; the
//                session-recovery legs read runs carrying an OpenCode session —
//                `--session <id>` sets it; the shim's `_gone`/`_archived`
//                suffixes select the recovery refusal branches).
//
// Output: JSON on stdout ({ artifactId, todoIds } / { runId }) so the specs can
// reference the seeded rows.
import { DatabaseSync } from 'node:sqlite';
import process from 'node:process';

const dbPath = process.env.E2E_DB_PATH;
if (!dbPath) {
    console.error('seed.mjs: E2E_DB_PATH is not set');
    process.exit(1);
}

function parseArgs(argv) {
    const [command, ...rest] = argv;
    const parsed = {
        command,
        ticket: null,
        stage: 'tasks',
        statuses: [],
        count: 1,
        agent: null,
        lineage: null,
        runStatus: 'stalled',
        role: null,
        session: null,
        blocked: null,
        targetKind: 'todo',
        target: null,
    };
    for (let i = 0; i < rest.length; i += 1) {
        const arg = rest[i];
        switch (arg) {
            case '--ticket':
                parsed.ticket = rest[++i];
                break;
            case '--stage':
                parsed.stage = rest[++i];
                break;
            case '--status':
                parsed.statuses.push(rest[++i]);
                break;
            case '--count':
                parsed.count = Number(rest[++i]);
                break;
            case '--agent':
                parsed.agent = rest[++i];
                break;
            case '--lineage':
                parsed.lineage = rest[++i];
                break;
            case '--run-status':
                parsed.runStatus = rest[++i];
                break;
            case '--role':
                parsed.role = rest[++i];
                break;
            case '--session':
                parsed.session = rest[++i];
                break;
            case '--blocked':
                parsed.blocked = rest[++i];
                break;
            case '--target-kind':
                parsed.targetKind = rest[++i];
                break;
            case '--target':
                parsed.target = rest[++i];
                break;
            default:
                console.error(`seed.mjs: unknown argument ${arg}`);
                process.exit(1);
        }
    }
    return parsed;
}

const now = new Date().toISOString();
const db = new DatabaseSync(dbPath);

try {
    const args = parseArgs(process.argv.slice(2));

    if (args.command === 'todos' || args.command === 'run') {
        if (!args.ticket) {
            console.error(`seed.mjs: the ${args.command} command requires --ticket <REF>`);
            process.exit(1);
        }
    }

    if (args.command === 'todos') {
        // One artifact per (ticket, stage) — reuse the stage's when present.
        let artifact = db
            .prepare('SELECT id FROM artifacts WHERE ticket_reference = ? AND stage = ?')
            .get(args.ticket, args.stage);
        if (!artifact) {
            const result = db
                .prepare('INSERT INTO artifacts (ticket_reference, stage, created_at, updated_at) VALUES (?, ?, ?, ?)')
                .run(args.ticket, args.stage, now, now);
            artifact = { id: Number(result.lastInsertRowid) };
        }

        // Todo ids are globally unique and never reused (design decision 6):
        // mint todo-{maxRowId+1} exactly like the repository does, so seeded
        // rows can never collide with repository-minted ids.
        const statuses = args.statuses.length > 0 ? args.statuses : ['future'];
        const todoIds = [];
        for (let i = 0; i < args.count; i += 1) {
            const status = statuses[i % statuses.length];
            const next = Number(db.prepare('SELECT COALESCE(MAX(id), 0) + 1 AS next FROM todos').get().next);
            db.prepare(
                'INSERT INTO todos (id, todo_id, status, assigned_agent, artifact_id, created_at, updated_at, lineage_todo_id) VALUES (?, ?, ?, ?, ?, ?, ?, ?)',
            ).run(next, `todo-${next}`, status, args.agent, artifact.id, now, now, args.lineage);
            todoIds.push(`todo-${next}`);
        }
        console.log(JSON.stringify({ artifactId: artifact.id, todoIds }));
    } else if (args.command === 'dependency') {
        if (!args.blocked || !args.target) {
            console.error('seed.mjs: the dependency command requires --blocked <todo-id> and --target <todo-id|REF>');
            process.exit(1);
        }
        const targetTodoId = args.targetKind === 'todo' ? args.target : null;
        const targetTicketReference = args.targetKind === 'ticket' ? args.target : null;
        db.prepare(
            'INSERT INTO dependencies (blocked_todo_id, target_kind, target_todo_id, target_ticket_reference, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)',
        ).run(args.blocked, args.targetKind, targetTodoId, targetTicketReference, now, now);
        console.log(JSON.stringify({ ok: true }));
    } else if (args.command === 'run') {
        const result = db
            .prepare(
                'INSERT INTO agent_runs (ticket_reference, role, session_name, opencode_session_id, status, thinking, signoff_iterations, heartbeat_count, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)',
            )
            .run(
                args.ticket,
                args.role,
                `${args.ticket} KANBYTE`,
                args.session,
                args.runStatus,
                'default',
                0,
                0,
                now,
                now,
            );
        console.log(JSON.stringify({ runId: Number(result.lastInsertRowid) }));
    } else {
        console.error(`seed.mjs: unknown command ${args.command} (expected todos|run)`);
        process.exit(1);
    }
} finally {
    db.close();
}
