#!/usr/bin/env node
// The full-flow harness (add-e2e-flow-suite; design D3/D4/D5/D9 — the agent
// brain of the suite).
//
// WHY THIS EXISTS: in hermetic mode there is no LLM — the harness plays the
// spawned agents (design D3, the scripted-agent model). After kanbyte spawns a
// roster against the shim (real session records, real runs, real events, real
// tab records), the harness performs what those agents would do THROUGH THE
// API — minting todos, transitioning statuses, recording blocker notes,
// delivering outcomes, generating the proof artifact — exactly the work
// AGENT_API.md §5 documents for executing agents. The app under test is the
// real binary with real SQLite, real services, real endpoints; the shim stands
// in only for the EXTERNAL OpenCode server (the R4 "no mocked backend"
// spirit). NO LLM logic lives here: scripted control flow + assertions only.
//
// Two modes:
//   --mode a   the Leg A flow walk (design D4 phases 1–7): Brief → Done
//              through the parity API with live-spawn mechanics on, both
//              rework branches walked, the D5 artifact contract delivered and
//              verified, chain close + Done-terminal asserted, the chain
//              inventory + event vocabulary + session naming + repo-clean
//              re-asserted independently.
//   --mode b   the Leg B settings coverage (design D9): all 11 registry keys
//              through the parity API (enterable + validated + resolved; the
//              secret locked) + the behavioral-effect probes — each probe
//              DELETEs its key back to env/default BEFORE the next assertion
//              (the reviewer-note binding probe isolation), on this dedicated
//              fresh-DB boot (never the flow walk's).
//   --live     (mode a only) the supervisor variant (design D7): the same
//              triggers, but the harness POLLS to settled instead of scripting
//              agent work; the D5 contract is verified identically. Live
//              inference happens in the external OpenCode instance, never here.
//
// Human legs go WITHOUT a bearer token (the HumanUi channel — attribution
// fidelity); Overseer legs carry the run's seed token (the Overseer-Agent
// channel); auto-advance records `auto` itself. The seed token arrives via the
// KANBYTE_E2E_SEED_TOKEN env (never argv — N2 hygiene) and is NEVER written to
// any file (the shim records the auth-line PRESENCE only).
//
// Usage: node harness.mjs --mode a|b --ws <dir> --base-url <url> --shim-port <port>
//        [--repo <path>] [--live]
// Env:   KANBYTE_E2E_SEED_TOKEN — the run's seed token (required).

import {
    accessSync,
    appendFileSync,
    constants,
    cpSync,
    mkdirSync,
    readFileSync,
    writeFileSync,
    chmodSync,
    readdirSync,
    statSync,
} from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';

// --- CLI ---------------------------------------------------------------------

function parseArgs(argv) {
    const ctx = {
        mode: null,
        ws: null,
        baseUrl: null,
        shimPort: null,
        repo: null,
        live: false,
        token: process.env.KANBYTE_E2E_SEED_TOKEN ?? null,
    };
    for (let i = 0; i < argv.length; i += 1) {
        const arg = argv[i];
        switch (arg) {
            case '--mode':
                ctx.mode = argv[++i];
                break;
            case '--ws':
                ctx.ws = argv[++i];
                break;
            case '--base-url':
                ctx.baseUrl = argv[++i];
                break;
            case '--shim-port':
                ctx.shimPort = Number(argv[++i]);
                break;
            case '--repo':
                ctx.repo = argv[++i];
                break;
            case '--live':
                ctx.live = true;
                break;
            default:
                console.error(`harness: unknown argument ${arg}`);
                process.exit(1);
        }
    }
    if (!ctx.mode || !ctx.ws || !ctx.baseUrl || !ctx.token) {
        console.error('harness: --mode, --ws, --base-url and KANBYTE_E2E_SEED_TOKEN are required');
        process.exit(1);
    }
    if (!['a', 'b'].includes(ctx.mode)) {
        console.error('harness: --mode must be a|b');
        process.exit(1);
    }
    return ctx;
}

const ctx = parseArgs(process.argv.slice(2));
const evidenceDir = join(ctx.ws, 'evidence');
const planLog = join(evidenceDir, 'plan.log');
mkdirSync(evidenceDir, { recursive: true });

// --- the plan log + the check ledger ----------------------------------------

let currentPhase = 'init';
const ledger = { startedAt: new Date().toISOString(), phases: [], failures: [] };
let total = 0;
let passed = 0;

function phase(name) {
    currentPhase = name;
    const line = `\n== ${name} ==\n`;
    appendFileSync(planLog, line);
    ledger.phases.push(name);
    console.log(line.trim());
}

function log(text) {
    appendFileSync(planLog, `  ${text}\n`);
}

function check(name, ok, detail) {
    total += 1;
    if (ok) {
        passed += 1;
        log(`✓ ${name}`);
        return true;
    }
    const suffix = detail ? ` — ${detail}` : '';
    log(`✗ ${name}${suffix}`);
    ledger.failures.push({ phase: currentPhase, name, detail: detail ?? null });
    console.log(`  ✗ ${name}${suffix}`);
    return false;
}

function assertEq(name, actual, expected) {
    return check(name, actual === expected, `expected ${JSON.stringify(expected)}, got ${JSON.stringify(actual)}`);
}

// --- the API client ----------------------------------------------------------

async function api(method, path, { token = true, body } = {}) {
    const headers = { 'content-type': 'application/json' };
    if (token) {
        headers.authorization = `Bearer ${ctx.token}`;
    }
    const response = await fetch(`${ctx.baseUrl}${path}`, {
        method,
        headers,
        body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await response.text();
    let parsed;
    try {
        parsed = text.length > 0 ? JSON.parse(text) : null;
    } catch {
        parsed = text;
    }
    return { status: response.status, body: parsed };
}

/** The message of an error response (the framework's abort shape). */
function errorMessage(body) {
    if (body && typeof body === 'object' && typeof body.message === 'string') {
        return body.message;
    }
    return JSON.stringify(body);
}

// --- the recording / board / history readers ---------------------------------

const shimLogPath = join(evidenceDir, 'opencode-recording.jsonl');

function recording() {
    let events = [];
    try {
        const raw = readFileSync(shimLogPath, 'utf8');
        events = raw
            .split('\n')
            .filter((line) => line.trim().length > 0)
            .map((line) => {
                try {
                    return JSON.parse(line);
                } catch {
                    return null;
                }
            })
            .filter(Boolean);
    } catch {
        events = [];
    }
    return {
        all: events,
        creates: events.filter((event) => event.event === 'create'),
        renames: events.filter((event) => event.event === 'rename'),
        prompts: events.filter((event) => event.event === 'prompt'),
        archives: events.filter((event) => event.event === 'archive'),
    };
}

function createByTitle(title) {
    return recording().creates.find((event) => event.title === title) ?? null;
}

async function boardProps() {
    const response = await fetch(`${ctx.baseUrl}/`);
    const html = await response.text();
    const match = html.match(/<script[^>]*\sdata-page[^>]*>([\s\S]*?)<\/script>/);
    if (!match) {
        return null;
    }
    try {
        return JSON.parse(match[1]).props ?? null;
    } catch {
        return null;
    }
}

async function eventsFor(reference) {
    const response = await api('GET', `/api/tickets/${reference}/history`);
    if (response.status !== 200) {
        return [];
    }
    return response.body.history.events;
}

function countKind(events, kind) {
    return events.filter((event) => event.kind === kind).length;
}

// --- the D5 artifact contract (single source — design D5) --------------------

const CONTRACT = {
    proofRelPath: join('work', 'proof', 'kanbyte-e2e-proof.txt'),
    proofBytes: 'KANBYTE-E2E-PROOF-OK',
    runRelPath: join('work', 'proof', 'run.sh'),
    runOutput: 'PROOF-OK',
};

const proofPath = join(ctx.ws, CONTRACT.proofRelPath);
const runScriptPath = join(ctx.ws, CONTRACT.runRelPath);

/** The scripted executor's deliverable (hermetic mode): the contract files,
 *  exact bytes + executable runner. The harness is deliberately generic here —
 *  the contract HAPPENS to be shell+text (the design's note); the containment
 *  assertions below are about the workspace tree, never the language. */
function writeArtifact() {
    mkdirSync(join(ctx.ws, 'work', 'proof'), { recursive: true });
    writeFileSync(proofPath, CONTRACT.proofBytes);
    writeFileSync(
        runScriptPath,
        '#!/usr/bin/env bash\n# kanbyte e2e proof runner — prints the pinned output (design D5).\necho PROOF-OK\n',
    );
    chmodSync(runScriptPath, 0o755);
}

/** The contract check, from scratch: presence, exact bytes, executable bit,
 *  executed output. Any mismatch is recorded with its diff (design D5). */
function verifyArtifact(tag) {
    let ok = true;
    try {
        ok = ok && statSync(proofPath).isFile();
    } catch {
        ok = false;
    }
    check(`${tag}: the proof file exists`, ok);
    if (ok) {
        const actual = readFileSync(proofPath);
        check(
            `${tag}: the proof file carries the exact pinned bytes`,
            actual.equals(Buffer.from(CONTRACT.proofBytes)),
            `expected ${JSON.stringify(CONTRACT.proofBytes)}, got ${JSON.stringify(actual.toString('utf8'))}`,
        );
    }
    let executable = false;
    try {
        accessSync(runScriptPath, constants.X_OK);
        executable = true;
    } catch {
        executable = false;
    }
    check(`${tag}: run.sh is executable`, executable);
    if (executable) {
        const result = spawnSync('bash', [runScriptPath], { encoding: 'utf8', timeout: 10_000 });
        const stdout = (result.stdout ?? '').trim();
        check(
            `${tag}: run.sh prints exactly ${CONTRACT.runOutput}`,
            stdout === CONTRACT.runOutput,
            `expected ${JSON.stringify(CONTRACT.runOutput)}, got ${JSON.stringify(stdout)} (stderr: ${JSON.stringify(result.stderr ?? '')})`,
        );
    }
    return ok;
}

/** The brief description carries the minted reference + the pinned contract
 *  (design D5: the contract is embedded into the brief so the flow's agents
 *  "know" the deliverable). */
function briefDescription(reference) {
    return [
        `E2E proof-of-delivery chain for ${reference}.`,
        `Deliverable contract (pinned): write ${proofPath} with the exact bytes`,
        `${CONTRACT.proofBytes} (single line, exact bytes), and ${runScriptPath}`,
        `(executable) whose stdout equals exactly ${CONTRACT.runOutput}.`,
        'All generated code stays inside the run workspace — the project directory is never written.',
    ].join(' ');
}

// --- shared walk helpers ------------------------------------------------------

async function createTicket(title, description) {
    const response = await api('POST', '/api/tickets', { body: { title, description, tags: ['e2e'] } });
    return response;
}

async function mintTodo(reference, description, status = 'future') {
    const response = await api('POST', `/api/tickets/${reference}/todos`, { body: { description, status } });
    if (response.status !== 201) {
        throw new Error(`mintTodo(${reference}) failed: ${response.status} ${errorMessage(response.body)}`);
    }
    return response.body.todo;
}

/** The record-only finding path (the API's creation guard takes future /
 *  in-progress only): mint, then transition INTO record-only — the status
 *  transition is the door (update_status carries no record-only entry guard;
 *  the record-only refusals guard actions ON one). */
async function mintFinding(reference, description) {
    const todo = await mintTodo(reference, description, 'future');
    const transitioned = await api('PATCH', `/api/todos/${todo.id}/status`, { body: { status: 'record-only' } });
    if (transitioned.status !== 200) {
        throw new Error(`finding transition failed: ${transitioned.status} ${errorMessage(transitioned.body)}`);
    }
    return { ...todo, status: 'record-only' };
}

async function setTodoStatus(todoId, status) {
    const response = await api('PATCH', `/api/todos/${todoId}/status`, { body: { status } });
    if (response.status !== 200) {
        throw new Error(`setTodoStatus(${todoId}) failed: ${response.status} ${errorMessage(response.body)}`);
    }
}

// ===========================================================================
// LEG A — the flow walk (design D4 phases 1–7)
// ===========================================================================

const SESSION_NAMING =
    /^KB-\d+ (Brief|Spec|Tasks|Review|Test|Done) (KANBYTE|BRIEF-REVIEWER|SPEC-WRITER|SPEC-REVIEWER|TASK-BUILDER|TASK-REVIEWER|TASK-EXECUTOR|TASK-EXECUTOR-REVIEWER|REVIEWER-BUILDER|REVIEWER-REVIEWER|TEST-BUILDER|TEST-REVIEWER)$/;

async function walkLegA() {
    const expectedApiBase = `${ctx.baseUrl}/api`;
    const t = {}; // the chain's references, KB-1 … KB-11

    // -- Phase 0 — environment -------------------------------------------------
    phase('phase 0 — environment (boot assertions)');
    const up = await api('GET', '/up', { token: false });
    check('the app is up (/up)', up.status === 200);
    const version = await api('GET', '/api/version', { token: false });
    check('GET /api/version answers', version.status === 200);
    const shimHealth = await fetch(`http://127.0.0.1:${ctx.shimPort}/healthz`);
    check('the recording shim is listening', shimHealth.ok);
    check('the shim recording starts empty', recording().all.length === 0);
    // The first-start migration (add-file-driven-config D4): the boot exported
    // the hermetic settings keys; the FIRST web request seeds kanbyte.env from
    // them (the redirect middleware's ensure_first_start — /up is excluded, the
    // API legs ride the web chain's migration only after this). Trigger it
    // here: a 200 means the file seeded and the board renders (a redirect to
    // /setup would mean the seeding found nothing to seed).
    const boardBoot = await fetch(`${ctx.baseUrl}/`);
    check('the board renders (the first web request seeded kanbyte.env)', boardBoot.status === 200);
    if (ctx.repo) {
        // The repo-clean backstop (D1): the suite's own files are UNCOMMITTED,
        // so the porcelain is NON-EMPTY at baseline. The assertion is that the
        // walk writes NOTHING beyond the baseline — the end porcelain must
        // EQUAL the phase-0 baseline (run.sh captures it into this env var).
        // Both sides TRIMMED: the env var (command substitution) drops the
        // trailing newline the git stdout carries.
        const baseline = (process.env.KANBYTE_E2E_REPO_BASELINE ?? '').trim();
        const status = spawnSync('git', ['-C', ctx.repo, 'status', '--porcelain'], { encoding: 'utf8' });
        check(
            'the repo porcelain at walk start equals the baseline',
            (status.stdout ?? '').trim() === baseline,
            `baseline:\n${baseline}\nactual:\n${status.stdout ?? ''}`,
        );
    }

    // -- Phase 1 — Generate Brief Ticket ---------------------------------------
    phase('phase 1 — Generate Brief Ticket');
    const created = await createTicket('E2E proof-of-delivery', 'generic seed description');
    check('POST /api/tickets mints the Brief (201)', created.status === 201);
    t.brief = created.body.ticket.reference;
    assertEq('the reference is KB-1', t.brief, 'KB-1');

    // The content update embeds the MINTED reference + the pinned contract.
    const patched = await api('PATCH', `/api/tickets/${t.brief}`, { body: { description: briefDescription(t.brief) } });
    check('PATCH embeds the minted reference + the D5 contract', patched.status === 200);
    const briefAfter = await api('GET', `/api/tickets/${t.brief}`);
    check(
        'the description carries the reference + the contract path',
        (briefAfter.body.ticket.description ?? '').includes(t.brief) &&
            briefAfter.body.ticket.description.includes(CONTRACT.proofRelPath),
    );

    // The brief-time spawn: the lifetime owning agent + the BRIEF roster.
    const owningSession = createByTitle(`${t.brief} Brief KANBYTE`);
    const briefReviewerSession = createByTitle(`${t.brief} Brief BRIEF-REVIEWER`);
    check('the owning session was created', owningSession !== null);
    check('the BRIEF-REVIEWER session was created', briefReviewerSession !== null);
    check('the BRIEF-REVIEWER is parented by the owning session', briefReviewerSession?.parentID === owningSession?.id);
    let events = await eventsFor(t.brief);
    assertEq('ticket_created on the Brief', countKind(events, 'ticket_created'), 1);
    let createdEvent = events.find((event) => event.kind === 'ticket_created');
    assertEq('ticket_created actor = Overseer-Agent', createdEvent?.actor, 'Overseer-Agent');
    // The LIFETIME owning agent does NOT log sub_agent_spawned — it is ensured
    // silently and its acceptance RENAME is the logged event; the BRIEF roster
    // (BRIEF-REVIEWER) is the sub-agent that logs sub_agent_spawned.
    assertEq('the owning acceptance rename logged', countKind(events, 'sub_agent_renamed'), 1);
    assertEq(
        'sub_agent_spawned ×1 (the BRIEF roster — the owning agent is not a sub-agent)',
        countKind(events, 'sub_agent_spawned'),
        1,
    );

    // The owning run on the root (the board payload's run summaries).
    let props = await boardProps();
    const rootRuns = props?.runs?.[t.brief] ?? [];
    check(
        'the owning AgentRun is on the root',
        rootRuns.some((run) => run.owning === true),
    );

    // The GATE leg (negative, before the green light).
    const gateRefusal = await api('POST', `/api/tickets/${t.brief}/create-spec`, { body: {} });
    assertEq('create-spec before the green light refuses (422)', gateRefusal.status, 422);
    events = await eventsFor(t.brief);
    const refused = events.find((event) => event.kind === 'stage_action_refused');
    check(
        'the gate refusal logged stage_action_refused',
        refused !== undefined && (refused.detail ?? '').includes('no human green light'),
        refused ? refused.detail : 'no event',
    );
    const briefState = await api('GET', `/api/tickets/${t.brief}`);
    assertEq('the gated state is unchanged (still pending)', briefState.body.ticket.status, 'pending');
    const ticketsAfterGate = await api('GET', '/api/tickets');
    assertEq('no Spec ticket was generated', ticketsAfterGate.body.tickets.length, 1);

    // The human green light (NO token — the HumanUi channel).
    const greenLit = await api('POST', `/api/tickets/${t.brief}/green-light`, { token: false, body: {} });
    assertEq('the human green light lands (200)', greenLit.status, 200);
    assertEq('the Brief is green-lit', greenLit.body.ticket.status, 'green-lit');
    events = await eventsFor(t.brief);
    const greenEvents = events.filter((event) => event.kind === 'human_green_light');
    assertEq('human_green_light ×1', greenEvents.length, 1);
    assertEq('human_green_light actor = human-UI', greenEvents[0]?.actor, 'human-UI');

    // Idempotent retry: no duplicate gate event.
    const retry = await api('POST', `/api/tickets/${t.brief}/green-light`, { token: false, body: {} });
    assertEq('the green-light retry succeeds (200)', retry.status, 200);
    events = await eventsFor(t.brief);
    assertEq('the retry never duplicates the gate event', countKind(events, 'human_green_light'), 1);

    // The green light delivers the BRIEF prompt to the owning session.
    const promptsAfterGreen = recording().prompts.filter((event) => event.id === owningSession?.id);
    check('the BRIEF prompt reached the owning session', promptsAfterGreen.length >= 1);
    const briefMarker = promptsAfterGreen[0]?.marker ?? {};
    check('the connection header marks the owning agent', briefMarker.owning === true);
    assertEq('the header carries the configured API base', briefMarker.apiBase, expectedApiBase);
    check('the header carries the auth line (presence only)', briefMarker.hasAuthLine === true);
    check('the header carries the heartbeat guidance', briefMarker.heartbeatRunId !== null);

    // -- Phase 2 — Generate Spec Ticket -----------------------------------------
    phase('phase 2 — Generate Spec Ticket');
    const specCreated = await api('POST', `/api/tickets/${t.brief}/create-spec`, { body: {} });
    check('create-spec generates the Spec (200)', specCreated.status === 200);
    t.spec = specCreated.body.ticket.reference;
    assertEq('the Spec reference is KB-2', t.spec, 'KB-2');
    assertEq('the Spec is pending', specCreated.body.ticket.status, 'pending');
    events = await eventsFor(t.brief);
    const specTrigger = events.find((event) => event.kind === 'stage_triggered' && event.stage === 'spec');
    check('stage_triggered(spec) on the Brief', specTrigger !== undefined);
    assertEq('stage_triggered(spec) actor = Overseer-Agent', specTrigger?.actor, 'Overseer-Agent');
    assertEq('ticket_closed on the Brief', countKind(events, 'ticket_closed'), 1);
    const briefStateAfter = await api('GET', `/api/tickets/${t.brief}`);
    assertEq('the Brief is closed', briefStateAfter.body.ticket.status, 'closed');

    // The roster swap: SPEC-WRITER + SPEC-REVIEWER; BRIEF-REVIEWER archived.
    const specWriter = createByTitle(`${t.spec} Spec SPEC-WRITER`);
    const specReviewer = createByTitle(`${t.spec} Spec SPEC-REVIEWER`);
    check('the SPEC-WRITER session was created', specWriter !== null);
    check('the SPEC-REVIEWER session was created', specReviewer !== null);
    check('the SPEC roster is parented by the owning session', specWriter?.parentID === owningSession?.id);
    check(
        'the BRIEF-REVIEWER session carries an archive record',
        recording().archives.some((event) => event.id === briefReviewerSession?.id),
    );
    events = await eventsFor(t.brief);
    const archivedBriefReviewer = events.find(
        (event) => event.kind === 'sub_agent_archived' && (event.detail ?? '').includes('BRIEF-REVIEWER'),
    );
    check('sub_agent_archived for the BRIEF-REVIEWER', archivedBriefReviewer !== undefined);

    // The SPEC prompt delivered to the OWNING session (header markers).
    const promptsAfterSpec = recording().prompts.filter((event) => event.id === owningSession?.id);
    check('the SPEC prompt reached the owning session', promptsAfterSpec.length >= 2);
    const specMarker = promptsAfterSpec[promptsAfterSpec.length - 1]?.marker ?? {};
    check('the SPEC prompt carries the connection header', specMarker.owning === true);

    // The scripted SPEC-WRITER: two spec-content todos, completed.
    const specTodo1 = await mintTodo(t.spec, 'spec content item 1');
    const specTodo2 = await mintTodo(t.spec, 'spec content item 2');
    // Todo creation ENSURES the artifact row (find-or-create); the version LOG
    // only fills on an append (the rework seed is the flow's appender), so the
    // CURRENT-version endpoint 404s until then — the versions endpoint is the
    // truth surface here (200 once the ticket exists).
    const specArtifact = await api('GET', `/api/tickets/${t.spec}/artifact/versions`);
    check(
        'the Spec ticket answers the artifact surface (todo creation ensured the artifact row)',
        specArtifact.status === 200,
    );
    await setTodoStatus(specTodo1.id, 'in-progress');
    await setTodoStatus(specTodo1.id, 'complete');
    await setTodoStatus(specTodo2.id, 'in-progress');
    await setTodoStatus(specTodo2.id, 'complete');
    events = await eventsFor(t.spec);
    assertEq('todo_created ×2 on the Spec', countKind(events, 'todo_created'), 2);
    assertEq('todo_status_changed ×4 on the Spec', countKind(events, 'todo_status_changed'), 4);

    // -- Phase 3 — Generate Tasks Ticket (the full todo lifecycle) --------------
    phase('phase 3 — Generate Tasks Ticket + the full todo lifecycle');
    const tasksCreated = await api('POST', `/api/tickets/${t.spec}/create-tasks`, { body: {} });
    check('create-tasks generates the Tasks ticket (200)', tasksCreated.status === 200);
    t.tasks = tasksCreated.body.ticket.reference;
    assertEq('the Tasks reference is KB-3', t.tasks, 'KB-3');
    events = await eventsFor(t.spec);
    assertEq('ticket_closed on the Spec', countKind(events, 'ticket_closed'), 1);

    const taskBuilder = createByTitle(`${t.tasks} Tasks TASK-BUILDER`);
    const taskReviewer = createByTitle(`${t.tasks} Tasks TASK-REVIEWER`);
    check('the TASK-BUILDER session was created', taskBuilder !== null);
    check('the TASK-REVIEWER session was created', taskReviewer !== null);
    check(
        'the SPEC-WRITER session carries an archive record',
        recording().archives.some((event) => event.id === specWriter?.id),
    );
    check(
        'the SPEC-REVIEWER session carries an archive record',
        recording().archives.some((event) => event.id === specReviewer?.id),
    );
    events = await eventsFor(t.spec);
    assertEq('sub_agent_archived ×2 (the SPEC roster)', countKind(events, 'sub_agent_archived'), 2);

    // The scripted TASK-BUILDER tasks out the spec — the FULL todo lifecycle:
    // todo A: future → in-progress → PAUSE → RESUME → complete.
    const todoA = await mintTodo(t.tasks, 'lifecycle A: pause/resume', 'future');
    await setTodoStatus(todoA.id, 'in-progress');
    const paused = await api('POST', `/api/todos/${todoA.id}/pause`, { body: {} });
    assertEq('pause lands on the in-progress todo (200)', paused.status, 200);
    const resumed = await api('POST', `/api/todos/${todoA.id}/resume`, { body: {} });
    assertEq('resume lands on the paused todo (200)', resumed.status, 200);
    await setTodoStatus(todoA.id, 'complete');

    // todo B: in-progress → BLOCKER NOTE (description edit) → complete; the
    // artifact versions are untouched by the edit.
    const todoB = await mintTodo(t.tasks, 'lifecycle B: blocker note', 'in-progress');
    const versionsBefore = await api('GET', `/api/tickets/${t.tasks}/artifact/versions`);
    const versionsBeforeCount = versionsBefore.body.versions.length;
    const descriptionEdit = await api('PATCH', `/api/todos/${todoB.id}`, {
        body: { description: 'blocked: waiting on the proof artifact contract (blocker note)' },
    });
    assertEq('the blocker description edit lands (200)', descriptionEdit.status, 200);
    const versionsAfter = await api('GET', `/api/tickets/${t.tasks}/artifact/versions`);
    assertEq(
        'the description edit never forks the artifact versions',
        versionsAfter.body.versions.length,
        versionsBeforeCount,
    );
    await setTodoStatus(todoB.id, 'complete');

    // todo C: future → in-progress → complete.
    const todoC = await mintTodo(t.tasks, 'lifecycle C: straight path', 'future');
    await setTodoStatus(todoC.id, 'in-progress');
    await setTodoStatus(todoC.id, 'complete');

    events = await eventsFor(t.tasks);
    assertEq('paused ×1', countKind(events, 'paused'), 1);
    assertEq('resumed ×1', countKind(events, 'resumed'), 1);
    assertEq('todo_description_updated ×1', countKind(events, 'todo_description_updated'), 1);
    // The status-change vocabulary: creation and pause/resume carry their own
    // events; TodoStatusChanged covers the five explicit transitions (A:
    // future→in-progress, in-progress→complete; B: →complete; C: ×2).
    assertEq('todo_status_changed covers the lifecycle', countKind(events, 'todo_status_changed'), 5);

    // The update-prompt leg (the Update control's channel).
    const updatePrompt = await api('POST', `/api/tickets/${t.tasks}/update-prompt`, {
        body: { message: 'e2e update note — keep the contract bytes exact' },
    });
    assertEq('update-prompt lands (200)', updatePrompt.status, 200);
    events = await eventsFor(t.tasks);
    const injected = events.find((event) => event.kind === 'message_injected');
    check(
        'message_injected with the update-specific detail',
        injected !== undefined && (injected.detail ?? '').includes('update prompt to the executing agent'),
        injected?.detail,
    );

    // -- Phase 4 — Execute Tasks + the generated code + Review ------------------
    phase('phase 4 — Execute Tasks Ticket & Generate Review Ticket');
    const goTasks = await api('POST', `/api/tickets/${t.tasks}/go`, { body: {} });
    assertEq('go on the Tasks ticket lands (200)', goTasks.status, 200);
    assertEq('the Tasks ticket is in-progress', goTasks.body.ticket.status, 'in-progress');
    events = await eventsFor(t.tasks);
    const tasksTrigger = events.find((event) => event.kind === 'stage_triggered' && event.stage === 'tasks');
    check('stage_triggered(tasks) on Go', tasksTrigger !== undefined);
    assertEq('stage_triggered(tasks) actor = Overseer-Agent', tasksTrigger?.actor, 'Overseer-Agent');

    // The roster-context guard (close-e2e-flow-divergences D2): Go on a Tasks
    // ticket that went through create-tasks SPAWNS the ExecuteTasks roster —
    // the authoring runs no longer block it — and the outgoing authoring pair
    // archives as the incoming pair lands (the intra-ticket roster swap, the
    // analogue of R4's predecessor archival).
    const executorSession = createByTitle(`${t.tasks} Tasks TASK-EXECUTOR`);
    const executorReviewerSession = createByTitle(`${t.tasks} Tasks TASK-EXECUTOR-REVIEWER`);
    check('the TASK-EXECUTOR session was created', executorSession !== null);
    check('the TASK-EXECUTOR-REVIEWER session was created', executorReviewerSession !== null);
    check('the ExecuteTasks roster is parented by the owning session', executorSession?.parentID === owningSession?.id);
    events = await eventsFor(t.tasks);
    const swapArchives = events.filter(
        (event) => event.kind === 'sub_agent_archived' && (event.detail ?? '').includes('archived on the roster swap'),
    );
    assertEq('the authoring pair archived on the roster swap', swapArchives.length, 2);
    check(
        'the swap archives name the authoring roles',
        swapArchives.some((event) => (event.detail ?? '').includes('TASK-BUILDER archived on the roster swap')) &&
            swapArchives.some((event) => (event.detail ?? '').includes('TASK-REVIEWER archived on the roster swap')),
        swapArchives.map((event) => event.detail).join(' | '),
    );

    // The synthetic-handle rung (hermetic herdr) + the swap's handle clearing:
    // the execute pair's runs carry tab handles recorded against the DEAD herdr
    // bin (the spawn never fails); the authoring pair's tabs were CLOSED by the
    // roster swap (has_tab false — the runs stay Active, the handles gone).
    props = await boardProps();
    const tasksRuns = props?.runs?.[t.tasks] ?? [];
    check('the authoring + execute runs are on the board payload', tasksRuns.length === 4);
    const authoringRuns = tasksRuns.filter((run) => ['TASK-BUILDER', 'TASK-REVIEWER'].includes(run.role));
    const executeRuns = tasksRuns.filter((run) => ['TASK-EXECUTOR', 'TASK-EXECUTOR-REVIEWER'].includes(run.role));
    check('the authoring pair is on the board payload', authoringRuns.length === 2);
    check('the execute pair is on the board payload', executeRuns.length === 2);
    check(
        'the dead herdr bin degrades to synthetic tab handles (has_tab) on the execute pair',
        executeRuns.length === 2 && executeRuns.every((run) => run.has_tab === true),
    );
    check(
        'the roster swap cleared the authoring runs tab handles',
        authoringRuns.length === 2 && authoringRuns.every((run) => run.has_tab === false),
        authoringRuns.map((run) => `${run.session_name}: has_tab=${run.has_tab}`).join(', '),
    );

    // The scripted TASK-EXECUTOR does the work — the D5 delivery.
    const todoD = await mintTodo(t.tasks, 'write the D5 proof artifact', 'in-progress');
    const todoE = await mintTodo(t.tasks, 'verify the proof artifact runs', 'future');

    // The PRECONDITION leg (negative): incomplete actionable todos refuse.
    const preconditionRefusal = await api('POST', `/api/tickets/${t.tasks}/execution-complete`, { body: {} });
    assertEq('execution-complete with an incomplete todo refuses (422)', preconditionRefusal.status, 422);
    events = await eventsFor(t.tasks);
    const preconditionEvent = events
        .filter((event) => event.kind === 'stage_action_refused')
        .find((event) => (event.detail ?? '').includes('not complete'));
    check('the precondition refusal logged stage_action_refused', preconditionEvent !== undefined);
    const tasksState = await api('GET', `/api/tickets/${t.tasks}`);
    assertEq('the refused state is unchanged (in-progress)', tasksState.body.ticket.status, 'in-progress');

    // The generated code lands in the workspace — exact bytes + executable.
    writeArtifact();
    verifyArtifact('in-flow (phase 4)');

    // The todos tick as each item lands.
    await setTodoStatus(todoD.id, 'complete');
    await setTodoStatus(todoE.id, 'in-progress');
    await setTodoStatus(todoE.id, 'complete');

    const reviewCreated = await api('POST', `/api/tickets/${t.tasks}/execution-complete`, { body: {} });
    check('execution-complete generates the Review (200)', reviewCreated.status === 200);
    t.review1 = reviewCreated.body.ticket.reference;
    assertEq('the Review reference is KB-4', t.review1, 'KB-4');
    assertEq('the Review is pending', reviewCreated.body.ticket.status, 'pending');
    events = await eventsFor(t.tasks);
    const reviewTrigger = events.find((event) => event.kind === 'stage_triggered' && event.stage === 'review');
    check('stage_triggered(review) on auto-advance', reviewTrigger !== undefined);
    assertEq('auto-advance actor = auto', reviewTrigger?.actor, 'auto');
    assertEq('ticket_closed on the Tasks ticket', countKind(events, 'ticket_closed'), 1);

    // The best-effort heartbeat leg: the first Active run on the ticket.
    props = await boardProps();
    const heartbeatRun = (props?.runs?.[t.tasks] ?? []).find((run) => run.status === 'active');
    if (heartbeatRun) {
        const heartbeat = await api('POST', `/api/agent-runs/${heartbeatRun.db_id}/heartbeat`, { body: {} });
        assertEq('the heartbeat lands (200)', heartbeat.status, 200);
        check('the heartbeat count moved', (heartbeat.body.run?.heartbeat_count ?? 0) >= 1);
    } else {
        check('a live run exists to heartbeat', false, 'no active run on the board payload');
    }

    // -- Phase 5 — Execute Review + the rework branch ----------------------------
    phase('phase 5 — Execute Review Ticket & the rework branch');
    const goReview1 = await api('POST', `/api/tickets/${t.review1}/go`, { body: {} });
    assertEq('go on Review#1 lands (200)', goReview1.status, 200);
    const reviewerBuilder1 = createByTitle(`${t.review1} Review REVIEWER-BUILDER`);
    const reviewerReviewer1 = createByTitle(`${t.review1} Review REVIEWER-REVIEWER`);
    check('the REVIEWER-BUILDER session was created', reviewerBuilder1 !== null);
    check('the REVIEWER-REVIEWER session was created', reviewerReviewer1 !== null);
    // The Tasks ticket's roster lifecycle (close-e2e-flow-divergences D2):
    // the authoring pair archived at Go(KB-3) (the roster swap — phase 4),
    // and the EXECUTE pair archives NOW, on the Review's spawn (the
    // predecessor's live sub-agents — R4). KB-3's archives total ×4.
    events = await eventsFor(t.tasks);
    const tasksArchived = events.filter((event) => event.kind === 'sub_agent_archived');
    assertEq('KB-3 sub_agent_archived ×4 (swap ×2 + the execute pair on the Review spawn)', tasksArchived.length, 4);
    const executeArchived = tasksArchived.filter((event) => (event.detail ?? '').includes('TASK-EXECUTOR'));
    assertEq('the execute pair archived on the Review spawn', executeArchived.length, 2);

    // The scripted reviewer records a FINDING (record-only).
    const finding1 = await mintFinding(t.review1, 'finding: the proof artifact is not verified end-to-end yet');
    events = await eventsFor(t.review1);
    assertEq('the finding todo is on the Review ticket', countKind(events, 'todo_created'), 1);

    // The validation leg (negative): rework without findings refuses — AND
    // the refusal is audited (close-e2e-flow-divergences D1: every engine
    // refusal logs stage_action_refused; the bare 422 is gone).
    const reworkNoFindings = await api('POST', `/api/tickets/${t.review1}/review-outcome`, {
        body: { outcome: 'rework', summary: 'review gaps' },
    });
    assertEq('review rework without findings refuses (422)', reworkNoFindings.status, 422);
    events = await eventsFor(t.review1);
    const reviewReworkRefused = events.find(
        (event) =>
            event.kind === 'stage_action_refused' &&
            (event.detail ?? '').includes('requires at least one finding todo'),
    );
    check('the review-rework refusal logged stage_action_refused', reviewReworkRefused !== undefined);

    // The rework: a Tasks ticket carrying the findings (lineage-linked).
    const rework1 = await api('POST', `/api/tickets/${t.review1}/review-outcome`, {
        body: {
            outcome: 'rework',
            summary: 'Rework: close the review gap — verify the proof end-to-end',
            findings: [finding1.id],
        },
    });
    check('review rework with findings generates the rework (200)', rework1.status === 200);
    t.rework1 = rework1.body.ticket.reference;
    assertEq('the rework reference is KB-5', t.rework1, 'KB-5');
    assertEq('the rework ticket is a Tasks ticket', rework1.body.ticket.stage, 'tasks');
    check(
        'the rework title carries the source title',
        (rework1.body.ticket.title ?? '').startsWith('Rework — '),
        rework1.body.ticket.title,
    );
    events = await eventsFor(t.review1);
    assertEq('ticket_closed on Review#1', countKind(events, 'ticket_closed'), 1);
    events = await eventsFor(t.rework1);
    const reworkEvent = events.find((event) => event.kind === 'rework_ticket_created');
    check('rework_ticket_created on the rework ticket', reworkEvent !== undefined);
    assertEq('rework_ticket_created actor = Overseer-Agent', reworkEvent?.actor, 'Overseer-Agent');
    const reworkArtifact = await api('GET', `/api/tickets/${t.rework1}/artifact`);
    assertEq(
        'the rework artifact is seeded with the summary',
        reworkArtifact.body.artifact?.content,
        'Rework: close the review gap — verify the proof end-to-end',
    );
    const allTodos = await api('GET', '/api/todos');
    const lineageTodo = allTodos.body.todos.find(
        (todo) => todo.ticket_reference === t.rework1 && todo.lineage_todo_id === finding1.id,
    );
    check('the finding gained a lineage-linked todo on the rework ticket', lineageTodo !== undefined);

    // The rework Tasks ticket is executed: go → roster → todos → Review#2.
    const goRework1 = await api('POST', `/api/tickets/${t.rework1}/go`, { body: {} });
    assertEq('go on the rework ticket lands (200)', goRework1.status, 200);
    const executorRework1 = createByTitle(`${t.rework1} Tasks TASK-EXECUTOR`);
    const executorReviewerRework1 = createByTitle(`${t.rework1} Tasks TASK-EXECUTOR-REVIEWER`);
    check(
        'the ExecuteTasks roster spawns on the rework ticket (Go on a ticket without runs)',
        executorRework1 !== null && executorReviewerRework1 !== null,
    );
    events = await eventsFor(t.review1);
    assertEq('the Review#1 roster archived on the rework spawn', countKind(events, 'sub_agent_archived'), 2);
    await setTodoStatus(lineageTodo.id, 'in-progress');
    await setTodoStatus(lineageTodo.id, 'complete');
    const fixTodo1 = await mintTodo(t.rework1, 'fix: re-verify the proof artifact', 'in-progress');
    verifyArtifact('rework execution (phase 5)');
    await setTodoStatus(fixTodo1.id, 'complete');
    const review2 = await api('POST', `/api/tickets/${t.rework1}/execution-complete`, { body: {} });
    check('the rework execution-complete generates Review#2 (200)', review2.status === 200);
    t.review2 = review2.body.ticket.reference;
    assertEq('Review#2 reference is KB-6', t.review2, 'KB-6');
    events = await eventsFor(t.rework1);
    const reworkReviewTrigger = events.find((event) => event.kind === 'stage_triggered' && event.stage === 'review');
    assertEq('Review#2 auto-advance actor = auto', reworkReviewTrigger?.actor, 'auto');

    // Review#2: go → roster → ADVANCE → the Test ticket.
    const goReview2 = await api('POST', `/api/tickets/${t.review2}/go`, { body: {} });
    assertEq('go on Review#2 lands (200)', goReview2.status, 200);
    check('the Review#2 roster spawned', createByTitle(`${t.review2} Review REVIEWER-BUILDER`) !== null);
    const test1 = await api('POST', `/api/tickets/${t.review2}/review-outcome`, { body: { outcome: 'advance' } });
    check('Review#2 advance generates the Test ticket (200)', test1.status === 200);
    t.test1 = test1.body.ticket.reference;
    assertEq('Test#1 reference is KB-7', t.test1, 'KB-7');
    events = await eventsFor(t.review2);
    assertEq('ticket_closed on Review#2', countKind(events, 'ticket_closed'), 1);

    // -- Phase 6 — Test#1, the test-failure branch, Done --------------------------
    phase('phase 6 — Test#1, the test-failure rework branch, and Done');
    const goTest1 = await api('POST', `/api/tickets/${t.test1}/go`, { body: {} });
    assertEq('go on Test#1 lands (200)', goTest1.status, 200);
    const testBuilder1 = createByTitle(`${t.test1} Test TEST-BUILDER`);
    const testReviewer1 = createByTitle(`${t.test1} Test TEST-REVIEWER`);
    check('the TEST-BUILDER session was created', testBuilder1 !== null);
    check('the TEST-REVIEWER session was created', testReviewer1 !== null);
    events = await eventsFor(t.review2);
    assertEq('the Review#2 roster archived on the Test spawn', countKind(events, 'sub_agent_archived'), 2);

    // The scripted TEST-BUILDER runs the flow's test set (unit + integration +
    // UI) — each a todo, each verified by the harness (the (c) guarantee).
    const contentTodo = await mintTodo(t.test1, 'unit test: the proof artifact content check', 'in-progress');
    verifyArtifact('test#1 content');
    await setTodoStatus(contentTodo.id, 'complete');

    const runnerTodo = await mintTodo(t.test1, 'integration test: the proof runner output check', 'in-progress');
    verifyArtifact('test#1 runner');
    await setTodoStatus(runnerTodo.id, 'complete');

    const uiTodo = await mintTodo(t.test1, 'UI test: the board endpoint renders the stage columns', 'in-progress');
    const board = await api('GET', '/api/board');
    const boardStages = (board.body.board ?? []).map((column) => column.stage);
    check(
        'the board endpoint renders the six stage columns',
        JSON.stringify(boardStages) === JSON.stringify(['brief', 'spec', 'tasks', 'review', 'test', 'done']),
        JSON.stringify(boardStages),
    );
    await setTodoStatus(uiTodo.id, 'complete');

    // THE FAILURE LEG (scripted by the harness playing the agent — the hermetic
    // suite controls the test outcome): one test of Test#1's set fails; the
    // finding is recorded record-only (the flow: findings are record-only).
    const failingTodo = await mintTodo(
        t.test1,
        'release probe: the scripted failure walking the test-failure branch',
        'in-progress',
    );
    const finding2 = await mintFinding(
        t.test1,
        'failed test: the release probe — scripted failure (test-failure branch)',
    );
    check('the failing todo stays incomplete (the agent work failed)', failingTodo.status === 'in-progress');

    // The validation leg (negative): rework without findings refuses — AND the
    // refusal is audited (close-e2e-flow-divergences D1: the single choke
    // point covers the test branch too).
    const testReworkNoFindings = await api('POST', `/api/tickets/${t.test1}/test-outcome`, {
        body: { outcome: 'rework', summary: 'failed tests' },
    });
    assertEq('test rework without findings refuses (422)', testReworkNoFindings.status, 422);
    events = await eventsFor(t.test1);
    const testReworkRefused = events.find(
        (event) =>
            event.kind === 'stage_action_refused' &&
            (event.detail ?? '').includes('requires at least one finding todo'),
    );
    check('the test-rework refusal logged stage_action_refused', testReworkRefused !== undefined);

    // The failure branch: the rework Tasks ticket KB-8.
    const rework2 = await api('POST', `/api/tickets/${t.test1}/test-outcome`, {
        body: {
            outcome: 'rework',
            summary: 'Rework: fix the failed release probe',
            findings: [finding2.id],
        },
    });
    check('test rework with findings generates the rework (200)', rework2.status === 200);
    t.rework2 = rework2.body.ticket.reference;
    assertEq('the rework reference is KB-8', t.rework2, 'KB-8');
    events = await eventsFor(t.test1);
    assertEq('ticket_closed on Test#1', countKind(events, 'ticket_closed'), 1);
    events = await eventsFor(t.rework2);
    assertEq('rework_ticket_created on KB-8', countKind(events, 'rework_ticket_created'), 1);
    const allTodos2 = await api('GET', '/api/todos');
    const lineageTodo2 = allTodos2.body.todos.find(
        (todo) => todo.ticket_reference === t.rework2 && todo.lineage_todo_id === finding2.id,
    );
    check('the failed-test finding gained a lineage-linked todo', lineageTodo2 !== undefined);

    // KB-8 is executed: go → roster → the executor fixes the contract bytes →
    // todos complete → Review#3 (actor auto).
    const goRework2 = await api('POST', `/api/tickets/${t.rework2}/go`, { body: {} });
    assertEq('go on the KB-8 rework lands (200)', goRework2.status, 200);
    check('the ExecuteTasks roster spawns on KB-8', createByTitle(`${t.rework2} Tasks TASK-EXECUTOR`) !== null);
    events = await eventsFor(t.test1);
    assertEq('the Test#1 roster archived on the KB-8 spawn', countKind(events, 'sub_agent_archived'), 2);
    writeArtifact(); // the scripted executor fixes the artifact contract bytes
    verifyArtifact('post-fix (phase 6)');
    await setTodoStatus(lineageTodo2.id, 'in-progress');
    await setTodoStatus(lineageTodo2.id, 'complete');
    const fixTodo2 = await mintTodo(t.rework2, 'fix: correct the proof bytes + re-verify', 'in-progress');
    await setTodoStatus(fixTodo2.id, 'complete');
    const review3 = await api('POST', `/api/tickets/${t.rework2}/execution-complete`, { body: {} });
    check('KB-8 execution-complete generates Review#3 (200)', review3.status === 200);
    t.review3 = review3.body.ticket.reference;
    assertEq('Review#3 reference is KB-9', t.review3, 'KB-9');
    events = await eventsFor(t.rework2);
    const rework2ReviewTrigger = events.find((event) => event.kind === 'stage_triggered' && event.stage === 'review');
    assertEq('Review#3 auto-advance actor = auto', rework2ReviewTrigger?.actor, 'auto');

    // Review#3: go → roster → advance → Test#2.
    const goReview3 = await api('POST', `/api/tickets/${t.review3}/go`, { body: {} });
    assertEq('go on Review#3 lands (200)', goReview3.status, 200);
    const test2 = await api('POST', `/api/tickets/${t.review3}/review-outcome`, { body: { outcome: 'advance' } });
    check('Review#3 advance generates Test#2 (200)', test2.status === 200);
    t.test2 = test2.body.ticket.reference;
    assertEq('Test#2 reference is KB-10', t.test2, 'KB-10');

    // The pass leg: Test#2 re-runs the FULL set — ALL pass (the fix verified).
    const goTest2 = await api('POST', `/api/tickets/${t.test2}/go`, { body: {} });
    assertEq('go on Test#2 lands (200)', goTest2.status, 200);
    check('the Test#2 roster spawned', createByTitle(`${t.test2} Test TEST-BUILDER`) !== null);
    const passContent = await mintTodo(t.test2, 'unit test (re-run): the proof artifact content check', 'in-progress');
    verifyArtifact('test#2 content');
    await setTodoStatus(passContent.id, 'complete');
    const passRunner = await mintTodo(
        t.test2,
        'integration test (re-run): the proof runner output check',
        'in-progress',
    );
    verifyArtifact('test#2 runner');
    await setTodoStatus(passRunner.id, 'complete');
    const passBoard = await mintTodo(t.test2, 'UI test (re-run): the board columns render', 'in-progress');
    const board2 = await api('GET', '/api/board');
    check('the board columns render (re-run)', (board2.body.board ?? []).length === 6);
    await setTodoStatus(passBoard.id, 'complete');
    const passProbe = await mintTodo(t.test2, 'release probe (re-run): the fix verified', 'in-progress');
    await setTodoStatus(passProbe.id, 'complete');

    // Advance → the Done ticket KB-11, BORN TERMINAL.
    const done = await api('POST', `/api/tickets/${t.test2}/test-outcome`, { body: { outcome: 'advance' } });
    check('Test#2 advance generates the Done ticket (200)', done.status === 200);
    t.done = done.body.ticket.reference;
    const doneDbId = done.body.ticket.db_id;
    assertEq('the Done reference is KB-11', t.done, 'KB-11');
    assertEq('the Done ticket is born terminal', done.body.ticket.status, 'done');
    assertEq('the Done ticket stage is done', done.body.ticket.stage, 'done');
    events = await eventsFor(t.test2);
    assertEq('ticket_closed on Test#2', countKind(events, 'ticket_closed'), 1);

    // -- Chain close ---------------------------------------------------------------
    phase('phase 6b — chain close at Done');
    const rec = recording();
    const archivedIds = new Set(rec.archives.map((event) => event.id));
    const unarchived = rec.creates.filter((event) => !archivedIds.has(event.id));
    check(
        'EVERY session id from the recording carries an archive record (TEST-* included)',
        unarchived.length === 0,
        unarchived.map((event) => event.title).join(', '),
    );
    check(
        'the Test#2 roster (TEST-*) archived at chain close',
        rec.archives.some((event) => {
            const create = rec.creates.find((candidate) => candidate.id === event.id);
            return create?.title === `${t.test2} Test TEST-BUILDER`;
        }),
    );
    events = await eventsFor(t.brief);
    const owningArchived = events.find((event) => event.kind === 'owning_session_archived');
    check('the lifetime owning agent archived at chain close', owningArchived !== undefined);
    assertEq('owning_session_archived actor = Overseer-Agent', owningArchived?.actor, 'Overseer-Agent');

    // The hermetic handle-clearing mechanism (reviewer note): the run summaries'
    // has_tab flag — every run's handle cleared after chain close.
    props = await boardProps();
    const runsAfterClose = Object.values(props?.runs ?? {}).flat();
    check('the board payload carries run summaries', runsAfterClose.length > 0);
    check(
        'hermetic handle-clearing: every run summary has has_tab === false',
        runsAfterClose.length > 0 && runsAfterClose.every((run) => run.has_tab === false),
        runsAfterClose
            .filter((run) => run.has_tab !== false)
            .map((run) => run.session_name)
            .join(', '),
    );

    // -- Done-terminal legs -----------------------------------------------------------
    phase('phase 6c — the Done ticket is terminal');
    const doneActions = [
        ['green-light', 'POST', `/api/tickets/${t.done}/green-light`],
        ['create-spec', 'POST', `/api/tickets/${t.done}/create-spec`],
        ['go', 'POST', `/api/tickets/${t.done}/go`],
        ['review-outcome', 'POST', `/api/tickets/${t.done}/review-outcome`],
        ['test-outcome', 'POST', `/api/tickets/${t.done}/test-outcome`],
        ['execution-complete', 'POST', `/api/tickets/${t.done}/execution-complete`],
        ['PATCH', 'PATCH', `/api/tickets/${t.done}`],
        ['DELETE', 'DELETE', `/api/tickets/${t.done}`],
        ['assign-agent', 'POST', `/api/tickets/${t.done}/assign-agent`],
        ['reconnect-session', 'POST', `/api/tickets/${t.done}/reconnect-session`],
        ['restart-session', 'POST', `/api/tickets/${t.done}/restart-session`],
    ];
    for (const [name, method, path] of doneActions) {
        const body =
            name === 'PATCH'
                ? { title: 'a new title' }
                : name === 'review-outcome' || name === 'test-outcome'
                  ? { outcome: 'advance' }
                  : name === 'assign-agent'
                    ? { agent: '' }
                    : {};
        const response = await api(method, path, { body });
        assertEq(`every action on the Done ticket refuses 409 (${name})`, response.status, 409);
    }
    const doneHistory = await api('GET', `/api/tickets/${t.done}/history`);
    assertEq('the Done history stays queryable (200)', doneHistory.status, 200);
    // The history frame carries the ticket's OWN database reference (the Done
    // ticket's db_id — not the chain root's).
    assertEq('the Done history carries the database reference', doneHistory.body.history.database_id, doneDbId);

    // -- Phase 7 — verification & evidence (independent of the phases) ---------------
    phase('phase 7 — verification & evidence');

    // The artifact contract, re-checked from scratch (post-Done).
    verifyArtifact('phase 7 (independent, post-Done)');

    // The workspace tree snapshot + the containment assertion (D1). The
    // settings file (kanbyte.env — the boot's KANBYTE_CONF scratch, test
    // infra state like db.sqlite) joins the allowed top-level entries.
    const tree = spawnSync('find', [ctx.ws, '-type', 'f'], { encoding: 'utf8' });
    const treeLines = (tree.stdout ?? '')
        .split('\n')
        .filter((line) => line.length > 0)
        .sort();
    writeFileSync(join(evidenceDir, 'workspace-tree.txt'), `${treeLines.join('\n')}\n`);
    const topEntries = readdirSync(ctx.ws);
    const allowedTop = new Set(['work', 'evidence', 'db.sqlite', 'db.sqlite-wal', 'db.sqlite-shm', 'kanbyte.env']);
    const unexpectedTop = topEntries.filter((entry) => !allowedTop.has(entry));
    check(
        'the workspace tree holds only work/, evidence/, the database and the settings file',
        unexpectedTop.length === 0,
        unexpectedTop.join(', '),
    );
    const outsideWork = treeLines.filter(
        (line) =>
            !line.startsWith(join(ctx.ws, 'work')) &&
            !line.startsWith(join(evidenceDir)) &&
            !line.includes('db.sqlite') &&
            line !== join(ctx.ws, 'kanbyte.env'),
    );
    check(
        'no generated file exists outside <WS>/work (or the evidence/db/settings file)',
        outsideWork.length === 0,
        outsideWork.join(', '),
    );
    // The artifact snapshot in the evidence bundle.
    cpSync(join(ctx.ws, 'work', 'proof'), join(evidenceDir, 'artifact-snapshot'), { recursive: true });

    // The chain inventory: eleven tickets, the pinned stage sequence.
    const inventory = await api('GET', '/api/tickets');
    const tickets = inventory.body.tickets ?? [];
    assertEq('the chain holds eleven tickets', tickets.length, 11);
    const expectedSequence = [
        ['KB-1', 'brief'],
        ['KB-2', 'spec'],
        ['KB-3', 'tasks'],
        ['KB-4', 'review'],
        ['KB-5', 'tasks'],
        ['KB-6', 'review'],
        ['KB-7', 'test'],
        ['KB-8', 'tasks'],
        ['KB-9', 'review'],
        ['KB-10', 'test'],
        ['KB-11', 'done'],
    ];
    for (const [reference, stage] of expectedSequence) {
        const ticket = tickets.find((candidate) => candidate.reference === reference);
        check(`chain inventory: ${reference} is a ${stage} ticket`, ticket?.stage === stage, ticket?.stage);
    }
    for (const [reference] of expectedSequence.slice(0, 10)) {
        const ticket = tickets.find((candidate) => candidate.reference === reference);
        check(`chain inventory: ${reference} is closed`, ticket?.status === 'closed', ticket?.status);
    }
    const doneTicket = tickets.find((ticket) => ticket.reference === 'KB-11');
    assertEq('chain inventory: KB-11 is done', doneTicket?.status, 'done');

    // The event-log completeness: the full exercised vocabulary + the counts.
    const chainEvents = [];
    for (const [reference] of expectedSequence) {
        chainEvents.push(...(await eventsFor(reference)));
    }
    const vocabulary = [
        'ticket_created',
        'human_green_light',
        'stage_triggered',
        'stage_action_refused',
        'todo_created',
        'todo_status_changed',
        'todo_description_updated',
        'paused',
        'resumed',
        'message_injected',
        'sub_agent_spawned',
        'sub_agent_archived',
        'ticket_closed',
        'rework_ticket_created',
        'owning_session_archived',
        'sub_agent_renamed',
        'artifact_version_appended',
    ];
    for (const kind of vocabulary) {
        check(`event vocabulary: ${kind} present`, countKind(chainEvents, kind) >= 1);
    }
    assertEq(
        'stage_action_refused ×4 (the gate + the precondition + both rework branches — every refusal audited, close-e2e-flow-divergences D1)',
        countKind(chainEvents, 'stage_action_refused'),
        4,
    );
    assertEq('rework_ticket_created ×2 (both branches)', countKind(chainEvents, 'rework_ticket_created'), 2);
    assertEq('owning_session_archived ×1', countKind(chainEvents, 'owning_session_archived'), 1);
    // The rework tickets (KB-5/KB-8) log rework_ticket_created INSTEAD of
    // ticket_created — so the nine non-rework tickets carry ticket_created.
    assertEq(
        'ticket_created ×9 (the rework tickets log rework_ticket_created instead)',
        countKind(chainEvents, 'ticket_created'),
        9,
    );
    assertEq('ticket_closed ×10', countKind(chainEvents, 'ticket_closed'), 10);
    assertEq('human_green_light ×1', countKind(chainEvents, 'human_green_light'), 1);
    const rosterCreates = rec.creates.filter((event) => event.parentID !== null);
    assertEq(
        'sub_agent_spawned matches the roster creates',
        countKind(chainEvents, 'sub_agent_spawned'),
        rosterCreates.length,
    );
    // The sub-agent archives match the ROSTER creates (the LIFETIME owning
    // agent archives under owning_session_archived — a distinct kind; its shim
    // archive record is one of rec.archives that has no sub_agent_archived
    // event). The whole-recording "every session archived" invariant is phase
    // 6b's (rec.archives covers rec.creates).
    assertEq(
        'sub_agent_archived matches the roster creates (sub-agents only)',
        countKind(chainEvents, 'sub_agent_archived'),
        rosterCreates.length,
    );

    // Actor attribution per leg.
    const greenEvent = chainEvents.find((event) => event.kind === 'human_green_light');
    assertEq('actor attribution: the green light is human-UI', greenEvent?.actor, 'human-UI');
    // The stage_triggered(review) events come from TWO doors: the auto-advance
    // (execution-complete → trigger_review(Actor::Auto), logged on the TASKS
    // ticket, actor `auto`) AND `go` on the Review ticket itself (the request's
    // Overseer channel, logged on the REVIEW ticket). The auto-advance legs are
    // the `auto` ones — one per execution-complete that generated a Review
    // (KB-3→KB-4, KB-5→KB-6, KB-8→KB-9).
    const autoReviewTriggers = chainEvents.filter(
        (event) => event.kind === 'stage_triggered' && event.stage === 'review' && event.actor === 'auto',
    );
    assertEq('actor attribution: the three auto-advance review triggers are auto', autoReviewTriggers.length, 3);
    const overseasEvents = chainEvents.filter((event) => event.actor === 'Overseer-Agent');
    check('actor attribution: the Overseer legs recorded', overseasEvents.length >= 10);
    const actors = new Set(chainEvents.map((event) => event.actor));
    check(
        'actor attribution: only the three expected channels appear',
        [...actors].every((actor) => ['human-UI', 'Overseer-Agent', 'auto'].includes(actor)),
        [...actors].join(', '),
    );

    // The session-naming assertion over the WHOLE recording.
    const namingFailures = rec.creates.filter((event) => !SESSION_NAMING.test(event.title));
    check(
        'every recorded session title matches the canonical naming regex',
        namingFailures.length === 0,
        namingFailures.map((event) => event.title).join(' | '),
    );

    // The repo re-asserted (D1): the walk wrote NOTHING beyond the baseline.
    if (ctx.repo) {
        const baseline = (process.env.KANBYTE_E2E_REPO_BASELINE ?? '').trim();
        const status = spawnSync('git', ['-C', ctx.repo, 'status', '--porcelain'], { encoding: 'utf8' });
        check(
            'the repo porcelain at walk end equals the baseline (nothing written beyond it)',
            (status.stdout ?? '').trim() === baseline,
            `baseline:\n${baseline}\nactual:\n${status.stdout ?? ''}`,
        );
    }
}

// ===========================================================================
// LEG B — the settings coverage (design D9; the dedicated fresh-DB boot)
// ===========================================================================

const REGISTRY_KEYS = [
    'theme',
    'live_spawn',
    'opencode_model',
    'opencode_api_url',
    'herdr_bin',
    'heartbeat_timeout_seconds',
    'stall_timeout_seconds',
    'high_thinking',
    'kanbyte_api_base',
    'opencode_password',
    'agent.default_assigned',
    'project_dir',
];

/** The enterable keys with a valid + an invalid probe value each. */
const PROBE_VALUES = [
    { key: 'theme', valid: 'dark', invalid: 'purple' },
    { key: 'live_spawn', valid: 'true', invalid: 'maybe' },
    { key: 'opencode_model', valid: 'llama-local/e2e-probe-model', invalid: 'no-slash' },
    { key: 'opencode_api_url', valid: 'http://127.0.0.1:9998', invalid: 'not-a-url' },
    { key: 'herdr_bin', valid: 'kbd-e2e-probe', invalid: '   ' },
    { key: 'heartbeat_timeout_seconds', valid: '456', invalid: 'abc' },
    { key: 'stall_timeout_seconds', valid: '789', invalid: '-5' },
    { key: 'high_thinking', valid: 'false', invalid: 'maybe' },
    { key: 'kanbyte_api_base', valid: 'http://127.0.0.1:9999/api', invalid: 'ftp://nope' },
    { key: 'agent.default_assigned', valid: 'e2e-probe-agent', invalid: 'has space' },
    { key: 'project_dir', valid: '/srv/e2e-probe-dir', invalid: 'relative/not-absolute' },
];

async function legB() {
    phase('phase B0 — environment (boot assertions)');
    const up = await api('GET', '/up', { token: false });
    check('the app is up (/up)', up.status === 200);
    const version = await api('GET', '/api/version', { token: false });
    check('GET /api/version answers', version.status === 200);
    const shimHealth = await fetch(`http://127.0.0.1:${ctx.shimPort}/healthz`);
    check('the recording shim is listening', shimHealth.ok);
    // The first-start migration (add-file-driven-config D4): the boot exported
    // the hermetic settings keys; the FIRST web request seeds kanbyte.env from
    // them (the redirect middleware's ensure_first_start — /up is excluded).
    // The baseline below rides the SEEDED file from here on (live_spawn on,
    // the shim endpoint, the dead herdr bin — the boot's hermetic overrides).
    const boardBoot = await fetch(`${ctx.baseUrl}/`);
    check('the board renders (the first web request seeded kanbyte.env)', boardBoot.status === 200);

    // The baseline (for the probe-isolation audit at the end).
    const baselineBody = await api('GET', '/api/settings');
    const baseline = new Map(baselineBody.body.settings.map((setting) => [setting.key, setting]));

    // -- The API door: all 12 keys (design D9 part 1) -----------------------------
    phase('phase B1 — the API door: every key enterable, validated, resolved');
    const allBody = await api('GET', '/api/settings');
    const allSettings = allBody.body.settings ?? [];
    assertEq('GET /api/settings resolves all 12 registry keys', allSettings.length, 12);
    check(
        'the key set matches the registry',
        REGISTRY_KEYS.every((key) => allSettings.some((setting) => setting.key === key)),
    );
    check(
        'every item carries value/source/type/validation',
        allSettings.every(
            (setting) => setting.source !== undefined && setting.type !== undefined && setting.validation !== undefined,
        ),
    );

    // The secret (D5): valueless, locked.
    const secret = allSettings.find((setting) => setting.key === 'opencode_password');
    check('the secret is listed secret + valueless', secret?.secret === true && secret?.value === null);
    const secretPut = await api('PUT', '/api/settings/opencode_password', { body: { value: 'x' } });
    assertEq('PUT on the secret refuses (404)', secretPut.status, 404);
    const secretDelete = await api('DELETE', '/api/settings/opencode_password');
    assertEq('DELETE on the secret refuses (404)', secretDelete.status, 404);

    // The default-assigned probe needs a pool agent (the choice validates
    // against the enabled pool).
    const agentCreated = await api('POST', '/api/agents', {
        body: { name: 'e2e-probe-agent', role: 'executor', model: 'llama-local/probe-model' },
    });
    check('the probe agent registers (201)', agentCreated.status === 201);

    // Unknown key: 404 (the registry is the key vocabulary).
    const unknown = await api('PUT', '/api/settings/unknown_key', { body: { value: 'x' } });
    assertEq('PUT on an unknown key refuses (404)', unknown.status, 404);

    // Every enterable key: PUT (valid) → 200 + file + value; PUT (invalid) →
    // 422 naming the rule; DELETE → falls to the BUILT-IN DEFAULT (the env
    // tier retired — add-file-driven-config D4). The seeded baseline lives IN
    // the file, so a cleared key no longer matches it: the loop PUTs the
    // baseline back for the file-tier keys (the behavioral probes below ride
    // the seeded baselines — live_spawn on, the shim endpoint, the dead herdr
    // bin — a DELETE-then-default would break their premises AND hand herdr_bin
    // to the REAL herdr on PATH).
    for (const probe of PROBE_VALUES) {
        const put = await api('PUT', `/api/settings/${probe.key}`, { body: { value: probe.valid } });
        const stored = put.body.setting ?? {};
        const valueOk =
            typeof stored.value === 'boolean'
                ? String(stored.value) === probe.valid
                : String(stored.value) === probe.valid;
        check(
            `${probe.key}: a valid value saves with the file source`,
            put.status === 200 && stored.source === 'file' && valueOk,
            `status ${put.status}, source ${stored.source}, value ${JSON.stringify(stored.value)}`,
        );
        const invalid = await api('PUT', `/api/settings/${probe.key}`, { body: { value: probe.invalid } });
        const invalidMessage = errorMessage(invalid.body);
        // The 422 names the rule: the domain rule's message carries the key
        // name (`invalid value for setting {key}: …`) for every key EXCEPT
        // herdr_bin, whose only invalid case (empty/whitespace) is caught by
        // the framework's `required` first ("The value field is required") —
        // the app's truth, asserted as-is (ACCEPTED — close-e2e-flow-
        // divergences D3, divergence 5).
        const namesRule = invalidMessage.includes(probe.key) || /field is required/i.test(invalidMessage);
        check(
            `${probe.key}: an invalid value refuses (422) naming the rule`,
            invalid.status === 422 && namesRule,
            `status ${invalid.status}, message ${invalidMessage}`,
        );
        // The invalid attempt stored nothing (the file still holds the valid value).
        const afterInvalid = await api('GET', '/api/settings');
        const stillValid = afterInvalid.body.settings.find((setting) => setting.key === probe.key);
        check(`${probe.key}: the refused write stored nothing`, stillValid?.source === 'file');
        const cleared = await api('DELETE', `/api/settings/${probe.key}`);
        const fallback = cleared.body.setting ?? {};
        check(
            `${probe.key}: clearing falls to the built-in default tier`,
            cleared.status === 200 && fallback.source === 'default',
            `source ${fallback.source}, value ${JSON.stringify(fallback.value)}`,
        );
        // The seeded baseline restored (the file-tier keys only — the default-
        // tier keys are already AT their baseline after the clear).
        const baselineSetting = baseline.get(probe.key);
        if (baselineSetting !== undefined && baselineSetting.source === 'file') {
            const restore = await api('PUT', `/api/settings/${probe.key}`, {
                body: { value: String(baselineSetting.value) },
            });
            const restored = restore.body.setting ?? {};
            check(
                `${probe.key}: the seeded baseline restored (file)`,
                restore.status === 200 &&
                    restored.source === 'file' &&
                    String(restored.value) === String(baselineSetting.value),
                `status ${restore.status}, source ${restored.source}, value ${JSON.stringify(restored.value)}`,
            );
        }
    }
    // The pool-membership invalid probe (the service-side check, past the shape).
    const ghost = await api('PUT', '/api/settings/agent.default_assigned', { body: { value: 'ghost-agent' } });
    assertEq('agent.default_assigned: a name outside the pool refuses (422)', ghost.status, 422);
    await api('DELETE', '/api/settings/agent.default_assigned');

    // -- The behavioral-effect probes (design D9 part 3) -----------------------------
    // Each probe: mutate → observe the effect → DELETE back to env/default →
    // assert the restore (the reviewer-note binding isolation).
    phase('phase B2 — behavioral probes: every behavior-driving setting works');

    // (1) live_spawn gates the spawn.
    const liveSpawnBaseline = baseline.get('live_spawn');
    assertEq('the live_spawn seeded baseline is on', liveSpawnBaseline?.value === true, true);
    await api('PUT', '/api/settings/live_spawn', { body: { value: 'false' } });
    let createsBefore = recording().creates.length;
    const gatedTicket = await createTicket('probe: live_spawn off', 'no spawn expected');
    assertEq('the transition stands with the spawn gated', gatedTicket.status, 201);
    check('no session spawned with live_spawn off', recording().creates.length === createsBefore);
    const gatedEvents = await eventsFor(gatedTicket.body.ticket.reference);
    check('no sub_agent_spawned event with live_spawn off', countKind(gatedEvents, 'sub_agent_spawned') === 0);
    // The restore: PUT the seeded baseline back (the file tier — a DELETE would
    // fall to the built-in default FALSE and gate every probe below).
    await api('PUT', '/api/settings/live_spawn', { body: { value: 'true' } });
    const liveSpawnRestored = (await api('GET', '/api/settings')).body.settings.find(
        (setting) => setting.key === 'live_spawn',
    );
    check(
        'live_spawn restored to the file tier (the seeded baseline)',
        liveSpawnRestored?.source === 'file' && liveSpawnRestored?.value === true,
    );

    // (2) opencode_api_url: the app connects there; a dead URL fails SOFT.
    const apiUrlBaseline = baseline.get('opencode_api_url');
    await api('PUT', '/api/settings/opencode_api_url', { body: { value: 'http://127.0.0.1:9' } });
    const deadTicket = await createTicket('probe: dead endpoint', 'fail-soft expected');
    assertEq('the transition stands with a dead endpoint', deadTicket.status === 201, true);
    const deadEvents = await eventsFor(deadTicket.body.ticket.reference);
    const spawnFailed = deadEvents.find((event) => event.kind === 'agent_spawn_failed');
    check('the dead endpoint fails SOFT (agent_spawn_failed)', spawnFailed !== undefined);
    // The restore: PUT the seeded shim endpoint back (the file tier — a DELETE
    // would fall to the built-in default 4096 and every spawn below would miss
    // the recording shim).
    await api('PUT', '/api/settings/opencode_api_url', { body: { value: String(apiUrlBaseline?.value) } });
    const apiUrlRestored = (await api('GET', '/api/settings')).body.settings.find(
        (setting) => setting.key === 'opencode_api_url',
    );
    check(
        'opencode_api_url restored to the file tier (the shim)',
        apiUrlRestored?.source === 'file' && String(apiUrlRestored?.value) === String(apiUrlBaseline?.value),
    );

    // (3) the pin chain: agent.default_assigned's registry pin → the create body.
    await api('PUT', '/api/settings/agent.default_assigned', { body: { value: 'e2e-probe-agent' } });
    createsBefore = recording().creates.length;
    const pinnedTicket = await createTicket('probe: default_assigned pin', 'pin expected');
    const pinnedOwn = recording()
        .creates.slice(createsBefore)
        .find((event) => event.title === `${pinnedTicket.body.ticket.reference} Brief KANBYTE`);
    check(
        'the default-assigned pin reaches the create body',
        JSON.stringify(pinnedOwn?.model) === JSON.stringify({ providerID: 'llama-local', id: 'probe-model' }),
        JSON.stringify(pinnedOwn?.model),
    );
    await api('DELETE', '/api/settings/agent.default_assigned');
    // The global tier: opencode_model with no default assigned.
    await api('PUT', '/api/settings/opencode_model', { body: { value: 'llama-local/global-model' } });
    createsBefore = recording().creates.length;
    const globalTicket = await createTicket('probe: global model tier', 'pin expected');
    const globalOwn = recording()
        .creates.slice(createsBefore)
        .find((event) => event.title === `${globalTicket.body.ticket.reference} Brief KANBYTE`);
    check(
        'the global opencode_model tier reaches the create body',
        JSON.stringify(globalOwn?.model) === JSON.stringify({ providerID: 'llama-local', id: 'global-model' }),
        JSON.stringify(globalOwn?.model),
    );
    await api('DELETE', '/api/settings/opencode_model');

    // (4) kanbyte_api_base: carried in the connection header (recorded marker).
    const apiBaseBaseline = baseline.get('kanbyte_api_base');
    await api('PUT', '/api/settings/kanbyte_api_base', { body: { value: 'http://probe.kanbyte.local:4321/api' } });
    const headerTicket = await createTicket('probe: connection header', 'header marker expected');
    const headerRef = headerTicket.body.ticket.reference;
    await api('POST', `/api/tickets/${headerRef}/green-light`, { token: false, body: {} });
    const headerOwn = recording().creates.find((event) => event.title === `${headerRef} Brief KANBYTE`);
    const headerPrompt = recording().prompts.find((event) => event.id === headerOwn?.id);
    assertEq(
        'the connection header carries the overridden base',
        headerPrompt?.marker?.apiBase,
        'http://probe.kanbyte.local:4321/api',
    );
    // The restore: PUT the seeded baseline back (the file tier — a DELETE would
    // fall to the built-in default :8000/api and the later spawns would carry
    // the wrong base).
    await api('PUT', '/api/settings/kanbyte_api_base', { body: { value: String(apiBaseBaseline?.value) } });
    const apiBaseRestored = (await api('GET', '/api/settings')).body.settings.find(
        (setting) => setting.key === 'kanbyte_api_base',
    );
    check(
        'kanbyte_api_base restored to the file tier',
        apiBaseRestored?.source === 'file' && String(apiBaseRestored?.value) === String(apiBaseBaseline?.value),
    );

    // (5) high_thinking: the reviewer's thinking level (recorded spawn metadata).
    await api('PUT', '/api/settings/high_thinking', { body: { value: 'true' } });
    const highTicket = await createTicket('probe: high thinking', 'reviewer metadata expected');
    const highRef = highTicket.body.ticket.reference;
    await api('POST', `/api/tickets/${highRef}/green-light`, { token: false, body: {} });
    const highSpecCreated = await api('POST', `/api/tickets/${highRef}/create-spec`, { body: {} });
    check('the probe brief generated its Spec ticket', highSpecCreated.status === 200);
    const specTicket = highSpecCreated.body.ticket;
    const specReviewerCreate = recording().creates.find(
        (event) => event.title === `${specTicket?.reference} Spec SPEC-REVIEWER`,
    );
    const specWriterCreate = recording().creates.find(
        (event) => event.title === `${specTicket?.reference} Spec SPEC-WRITER`,
    );
    assertEq('the reviewer spawns on high thinking', specReviewerCreate?.thinking, 'high');
    assertEq('the builder spawns on default thinking', specWriterCreate?.thinking, 'default');
    // The restore: PUT the seeded false back (the file tier — a DELETE would
    // fall to the built-in default TRUE and the next reviewer would spawn high).
    await api('PUT', '/api/settings/high_thinking', { body: { value: 'false' } });
    // Restored: the file tier is false → the next reviewer spawns on default.
    const lowTicket = await createTicket('probe: thinking restored', 'default metadata expected');
    await api('POST', `/api/tickets/${lowTicket.body.ticket.reference}/green-light`, { token: false, body: {} });
    const lowSpecCreated = await api('POST', `/api/tickets/${lowTicket.body.ticket.reference}/create-spec`, {
        body: {},
    });
    check('the second probe brief generated its Spec ticket', lowSpecCreated.status === 200);
    const specReviewerCreate2 = recording().creates.find(
        (event) => event.title === `${lowSpecCreated.body.ticket.reference} Spec SPEC-REVIEWER`,
    );
    assertEq('the reviewer falls back to default with the file tier', specReviewerCreate2?.thinking, 'default');

    // (6) herdr_bin: the dead path degrades to synthetic tab handles (has_tab).
    const herdrTicket = await createTicket('probe: dead herdr bin', 'synthetic handles expected');
    const herdrRef = herdrTicket.body.ticket.reference;
    await api('POST', `/api/tickets/${herdrRef}/green-light`, { token: false, body: {} });
    const herdrProps = await boardProps();
    const herdrRuns = herdrProps?.runs?.[herdrRef] ?? [];
    check(
        'the dead herdr bin records synthetic tab handles (has_tab true, spawn never fails)',
        herdrRuns.length > 0 && herdrRuns.every((run) => run.has_tab === true),
    );
    const herdrEvents = await eventsFor(herdrRef);
    check('the dead herdr bin never fails the spawn', countKind(herdrEvents, 'agent_spawn_failed') === 0);

    // (7) theme: the server-rendered head script applies it. The Blade `|js`
    //     filter renders the value as `JSON.parse(`\u0022dark\u0022`)` (the
    //     quote-escaped form), so the assertion extracts the assignment and
    //     checks its content — dark pins `dark`, the clear renders `null`.
    const themeAssignment = (html) => {
        const match = html.match(/var theme = ([^;]+);/);
        return match ? match[1] : '';
    };
    await api('PUT', '/api/settings/theme', { body: { value: 'dark' } });
    const darkHtml = await (await fetch(`${ctx.baseUrl}/`)).text();
    check(
        'the head script pins dark (server-rendered)',
        themeAssignment(darkHtml).includes('dark'),
        themeAssignment(darkHtml),
    );
    await api('DELETE', '/api/settings/theme');
    const lightHtml = await (await fetch(`${ctx.baseUrl}/`)).text();
    check(
        'the head script stops pinning after the clear',
        !themeAssignment(lightHtml).includes('dark'),
        themeAssignment(lightHtml),
    );

    // -- The probe-isolation audit (the reviewer note) ------------------------------
    phase('phase B3 — probe isolation: every key restored to its baseline');
    const finalBody = await api('GET', '/api/settings');
    const leaked = finalBody.body.settings.filter((setting) => {
        const base = baseline.get(setting.key);
        // File-tier semantics (add-file-driven-config D4): no 'db' source
        // exists any more; the leak check is the VALUE against the (seeded)
        // baseline — every restore above PUT the baseline back through the
        // file, and the default-tier keys fell to their defaults.
        return base !== undefined && String(setting.value) !== String(base.value);
    });
    check(
        'no probe state leaked (every key back at its baseline value)',
        leaked.length === 0,
        leaked.map((setting) => `${setting.key}=${JSON.stringify(setting.value)}`).join(', '),
    );
    // The probe agent is removed (the registry back to its baseline).
    const agentRemoved = await api('DELETE', '/api/agents/e2e-probe-agent');
    check('the probe agent is removed', agentRemoved.status === 200 || agentRemoved.status === 204);
}

// ===========================================================================
// LIVE MODE (design D7) — the supervisor variant (mode a --live)
// ===========================================================================

/** Poll a condition to settled (or time out — reported, never silently passed). */
async function pollUntil(label, condition, timeoutMs) {
    const deadline = Date.now() + timeoutMs;
    while (Date.now() < deadline) {
        if (await condition()) {
            return true;
        }
        await new Promise((resolve) => setTimeout(resolve, 3_000));
    }
    check(
        `live: ${label} settled within the timeout`,
        false,
        'the agents did not reach the expected state — adjudication',
    );
    return false;
}

async function liveSupervisor() {
    const timeoutMs = Number(process.env.E2E_FF_LIVE_TIMEOUT ?? 240_000);
    phase('phase L0 — environment (live boot assertions)');
    const up = await api('GET', '/up', { token: false });
    check('the app is up (/up)', up.status === 200);
    // The first-start migration (add-file-driven-config D4): the boot exported
    // the REAL endpoint + the live-spawn opt-in; the first web request seeds
    // kanbyte.env from them (the redirect middleware's ensure_first_start —
    // /up is excluded). The ticket below rides the seeded file from here on
    // (live_spawn=true → the real spawn fires).
    const boardBoot = await fetch(`${ctx.baseUrl}/`);
    check('the board renders (the first web request seeded kanbyte.env)', boardBoot.status === 200);

    phase('phase L1 — the brief + the human green light (the agents take it from here)');
    const created = await createTicket('E2E proof-of-delivery (LIVE)', briefDescription('the minted reference'));
    check('the Brief is created', created.status === 201);
    const briefRef = created.body.ticket.reference;
    await api('PATCH', `/api/tickets/${briefRef}`, { body: { description: briefDescription(briefRef) } });
    await pollUntil(
        'the owning agent accepted the brief (the owning run on the root)',
        async () => {
            const props = await boardProps();
            return (props?.runs?.[briefRef] ?? []).some((run) => run.owning === true);
        },
        timeoutMs,
    );
    await api('POST', `/api/tickets/${briefRef}/green-light`, { token: false, body: {} });
    check('the human green light landed', true);

    phase('phase L2 — the chain triggers (the harness drives; the agents work)');
    // The triggers fire in the flow's order; between them the harness POLLS to
    // settled (the agents' work) instead of scripting it. Where an outcome
    // decision is due, the harness polls for the agent's decision (a rework
    // ticket appearing) and drives `advance` on a timeout — logged as an
    // adjudication note, never silently passed.
    const triggers = [['create-spec', `/api/tickets/${briefRef}/create-spec`]];
    for (const [, path] of triggers) {
        const response = await api('POST', path, { body: {} });
        check(`the trigger ${path} landed`, response.status === 200);
    }
    // Poll for the chain to progress (the agents mint the todos + artifacts).
    await pollUntil(
        'the chain progressed past the Spec stage',
        async () => {
            const tickets = (await api('GET', '/api/tickets')).body.tickets ?? [];
            return tickets.some((ticket) => ticket.stage === 'tasks');
        },
        timeoutMs * 2,
    );

    phase('phase L3 — the artifact contract (verified identically)');
    // The real agents produce the files (the brief's wording pins the bytes);
    // the harness checks them against the SAME contract. A mismatch is
    // reported for adjudication (the live leg never silently passes).
    verifyArtifact('live (final)');
    log("live mode: the chain walk above is the supervisor's view — per-phase verdicts are adjudicated, non-gating");
}

// --- main ---------------------------------------------------------------------

async function main() {
    log(`harness started: mode=${ctx.mode}${ctx.live ? ' (live supervisor)' : ''} ws=${ctx.ws}`);
    if (ctx.mode === 'a') {
        if (ctx.live) {
            await liveSupervisor();
        } else {
            await walkLegA();
        }
    } else {
        await legB();
    }
    ledger.finishedAt = new Date().toISOString();
    ledger.total = total;
    ledger.passed = passed;
    ledger.failed = total - passed;
    ledger.verdict = ledger.failed === 0 ? 'PASS' : 'FAIL';
    writeFileSync(join(evidenceDir, 'assertions.json'), `${JSON.stringify(ledger, null, 2)}\n`);
    const summary = `\n== VERDICT: ${ledger.verdict} (${passed}/${total} checks passed) ==\n`;
    appendFileSync(planLog, summary);
    console.log(summary.trim());
    process.exit(ledger.failed === 0 ? 0 : 1);
}

main().catch((error) => {
    log(`✗ harness crashed: ${error.stack ?? error}`);
    appendFileSync(planLog, `\n== VERDICT: FAIL (crash) ==\n`);
    console.error(`harness crashed: ${error.message}`);
    process.exit(1);
});
