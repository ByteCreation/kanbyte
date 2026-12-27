# Design: Project-Committed Stage Prompt Files

## The system, end to end

KanByte delivers one markdown briefing per stage trigger (green light, create-
spec, create-tasks, Go) to the ticket's lifetime agent. This change moves those
briefings out of the database and into **markdown files the project commits**,
with the app's stock files as the always-working fallback.

### Layout — two homes for the six prompts

**Stock defaults (the app).** Six files live in the app tree at
`kanbyte/prompts/` — `brief.md`, `spec.md`, `tasks.md`, `review.md`, `test.md`,
`done.md` — authored for the single-ticket lifecycle. They are the canonical
source, embedded into the binary with `include_str!` (so every build always
carries them, in both deployment shapes) **and** shipped in the packaged payload
at `.kanbyte/app/prompts/` (so the manual "copy the defaults into my paths"
door has real files to copy in an in-project deployment).

**Project prompts (the project).** The customizable copies live at
`<project_dir>/kanbyte/prompts/<stage>.md` — the same six names, one level up
from the vendored tool, **outside** `.kanbyte/`. The project's `.gitignore`
ignores `.kanbyte/` wholesale (the vendor model); a top-level `kanbyte/`
directory is not part of that ignore, so the prompt files are committable with
**no gitignore change** and are versioned by the project's own git. This is the
"pair with any project, customize as they go, manage customizations by version
control" shape the owner asked for.

Why top-level `kanbyte/prompts/` and not `.kanbyte/prompts/`: the subtree is
gitignored by default, so files inside it are *not* committable without
rewriting the install's ignore strategy (a platform-and-testing + installer
change). Keeping the committable config outside the ignored vendor subtree
satisfies the commit intent with zero ignore churn. In kanbyte's own repo the
convention maps onto the app tree (`kanbyte/prompts/` *is* the app's prompts
directory) — benign dogfooding: kanbyte's own repo uses its stock files as its
project files; the dev instance runs with `project_dir` unset, so it resolves
stock-only regardless.

### Resolution — project file over stock, read per use

For each stage `S`, the resolver answers:

1. If `project_dir` is set **and** `<project_dir>/kanbyte/prompts/<S>.md`
   exists and is non-blank → that file's content (source `project`).
2. Otherwise → the embedded stock file for `S` (source `default`).

Blank means unset — the same convention the settings file uses. A missing
directory simply means "no customization yet": every stage resolves stock, so a
fresh project works out of the box with zero setup (the minimum-friction goal).

Resolution is **uncached** — the file is read per use (per trigger, per endpoint
call). This is deliberate and differs from kanbyte.env's read-once cache: prompts
are *content*, and the owner's model is "edit the file, git commits it, the next
trigger uses it." A hand-edited or `git pull`-ed prompt file therefore reaches
the running app on the next trigger with **no restart and no flush-cache** dance.
The reads are six small files per trigger at most — negligible.

### Delivery rewire

`deliver_stage_prompt` (live_spawn.rs) currently calls
`StagePromptStore::current(stage)`, self-heals an unseeded store, and 404s when
unseeded. It becomes: resolve via the file resolver (which can **never** 404 —
stock always exists), and deliver `header + prompt` exactly as today. The
`execution_prompt_stage` mapping (Go on a stage delivers the *next* stage's
prompt: Tasks→Review, Review→Test, Test→Done; generation triggers deliver their
own stage) is **unchanged** — only the prompt's source changes. The stock files
keep the Flow.drawio lane keying (a stage's file briefs the work that *produces*
the next stage's ticket state), re-worded for single-ticket semantics.

### Restore-to-default — copy the defaults in

The owner's restore mechanism is **copying the stock files into the project
paths**. Three doors, one semantic — the stock content lands *in* the project
file (the file remains, so it stays visible and diffable in git):

- **Manual:** copy `.kanbyte/app/prompts/*.md` (in-project) or
  `kanbyte/prompts/*.md` (source tree) into `<project_dir>/kanbyte/prompts/`.
- **Console:** `kanbyte:prompts-init` materializes the stock files into the
  project directory (idempotent — skips existing files; `--force` overwrites =
  restore). Target: the `project_dir` setting, or an explicit path argument.
- **Settings / API:** the per-stage **Restore default** control and
  `POST /api/prompts/{stage}/restore-default` write the stock content into the
  project file.

After a restore the file exists with stock content, so its source badge reads
`project` (a project file is in use) even though the content equals stock — that
is accurate and git-friendly (the diff shows the revert to stock). A user who
wants the badge to read `default` deletes the file (a manual `git rm`); that is
the fall-through path, not a required door.

### HTTP surface

| Endpoint | Scope | Change |
| --- | --- | --- |
| `GET /api/prompts` | `prompts:read` | index — per stage: resolved `content` + `source` (`project`/`default`); the DB `version` field is dropped |
| `GET /api/prompts/{stage}` | `prompts:read` | resolved content + source; 422 unknown stage |
| `GET /api/prompts/{stage}/versions` | — | **REMOVED** — the project's git history is the version log |
| `PUT /api/prompts/{stage}` | `prompts:write` | **NEW** — write the project file (create dir + file as needed); body `{"content": …}` |
| `POST /api/prompts/{stage}/restore-default` | `prompts:write` | **NEW** — write the stock content into the project file |

`prompts:write` is a new scope (semantic precision over a smaller vocabulary —
the project's established E-1b principle). The prompts resource is no longer
"agent-API-only": the Settings section is a UI consumer, so the parity matrix
rows gain a UI mapping and the resource joins the dual-path contract tests.

### Settings section

A dedicated **Stage prompts** section renders in the settings nav **before
Developer** (the Developer-last invariant holds). The pane lists the six stages
in flow order, each row showing its source badge (`project` / `default`), a
markdown editor, **Save** (`PUT /api/prompts/{stage}`), and **Restore default**
(`POST /api/prompts/{stage}/restore-default`). Helper text names the file
location (`<project_dir>/kanbyte/prompts/`) and the version-control story
("commit these files to keep your customizations"). Writes travel the parity
endpoints — no human-only path. The section is a dedicated pane (not a registry
group): prompts are files, not kanbyte.env keys, so they carry no `SettingKey`;
the shell renders it alongside the registry-group sections.

### Retirement of the DB path (forward-only)

The `stage_prompts` table and its migration **stay** (forward-only — no drop, no
data loss; rows go inert). The now-unreachable DB path is retired in code,
mirroring the redesign's dead-chain-code decision: `StagePromptStore`, the
sqlite `stage_prompts` repository, the `kanbyte:seed-prompts` command, and the
`StagePromptVersionAppended` event kind. **Event kind removal (reviewer-verified
safe):** `event_kind_from_stored` (infra/sqlite/mapping.rs) returns `None` for
unknown kind strings, and the History handler serves raw `StoredEvent` rows (kind
as string) — so legacy `stage_prompt_version_appended` rows keep rendering after
removal. Remove the `EventKind` variant outright; no deprecation needed.

### kanbyte.env wording reconciliation

The example file currently frames the real kanbyte.env as "GITIGNORED." The
owner's model: kanbyte.env carries **no secrets** (D5 keeps them env-only) and
is **intended to be committed** in user projects; kanbyte's own dev repo keeps
its instance gitignored. The example's wording is reconciled, and the settings
spec's gitignore clause is MODIFIED to match. The `.kanbyte/` wholesale-ignore
default (platform-and-testing) is **not** touched here — a project that wants to
commit kanbyte.env uses the documented CONTENTS-ignore variant
(`.kanbyte/*` + `!.kanbyte/…`); making committed config the install *default* is
a deliberate follow-up, not part of this change.

## Stock-prompt content guidance

The six stock files are **re-authored for the single-ticket lifecycle** — the
chain-era `FLOW_SEED_PROMPTS` wording (archive-the-previous-roster directives
keyed to chain stages, "generate an openspec entry", "A Tasks ticket is created",
"the Review ticket can be closed") is residue the single-ticket model has
outgrown. The new stock prompts derive from the pinned `Flow.drawio` lanes (the
KanByte Agent cells) re-expressed in single-ticket terms: stages advance **in
place** on one ticket, rework **steps the same ticket back to Tasks** (no
successor ticket, no close), and the lifetime agent + its stage roster live in
one herdr workspace.

Every stock prompt covers the same spine:

- **Role + stage goal** — what this stage's KanByte agent is driving toward
  (the lane's action), in single-ticket terms.
- **Inputs** — the ticket reference, the stage artifacts (read through the API),
  and the connection header (API base, project docroot, lifetime run id).
- **KanByte API reality** — artifacts are **read-only** through the API (content
  is seeded server-side by triggers; there is no agent-facing artifact content-
  write endpoint). Work products therefore live as **project files identified by
  the ticket reference**, and the agent advances the stage through the API
  (outcome endpoints, todo transitions) — the artifact records progression, the
  project file carries the content.
- **D1 workspace discipline** — production work happens in the project repo
  (in-project) / the project docroot the header names; test output stays in the
  isolated workspace. Steering rides ticket content / the header, never the API.
- **The roster** — the stage's designated specialists (per the roster diagram),
  named `{ref} {Stage} {ROLE}`, with the thinking-level policy.

### Per-stage guidance

- **brief** — take the human green-lit brief; populate the ticket's UI fields
  (title, unique reference, description); name the session `{ref} KANBYTE`. The
  reference minted here persists for the ticket's whole life.
- **spec** — see the full draft below (the owner's emphasis).
- **tasks** — task out the spec into the Tasks artifact's todos (each todo a
  unique id for the card UI + progress tracking); the reviewer pair green-lights
  the task list; iterate to sign-off.
- **review** — execute the Tasks todos with the TASK-EXECUTOR pair, ticking each
  todo on the card as it completes (description/progress UI maintained); blockers
  are recorded on the todo and escalated to a human via OpenCode/herdr; sign-off
  gates completion.
- **test** — evaluate the original brief against the executed work with the
  REVIEWER pair; gaps/failures are recorded as record-only findings and the
  ticket **steps back to Tasks on the same ticket** (carrying finding lineage) —
  no successor ticket, no close; a clean review advances.
- **done** — run the TEST pair against the test plan, ticking each test; a failed
  test steps the ticket back to Tasks (same ticket, findings as record-only
  todos); all-pass advances the ticket to Done, where every agent + the workspace
  close.

### Spec-stage stock prompt (full draft)

The spec stage is where the customization-structure awareness matters most: the
spec agent authors the change's specification **as project-committed markdown**,
and must understand that kanbyte's own behavior in this project is configured by
the very prompt files this change introduces. Draft:

```markdown
You are the KanByte agent for ticket {ticket_ref}, at the Spec stage. The ticket
has been green-lit by the human; your job is to produce its specification.

Work in the project docroot named in the connection header. The specification is
a project-committed markdown artifact — kanbyte's API artifacts are read-only, so
you author the spec as files in the project (the project's spec convention,
identified by the ticket reference {ticket_ref}) and record stage progression
through the kanbyte API, never by writing artifact content.

Before you author, understand how this project configures kanbyte: its stage
prompts live in kanbyte/prompts/<stage>.md (committed to the project, falling
back to kanbyte's stock defaults). If this change touches how kanbyte's agents
are briefed, your spec must account for that structure — the prompt files are
part of the project's committed configuration.

Spin up the SPEC-WRITER and SPEC-REVIEWER roster (named {ticket_ref} Spec
SPEC-WRITER / SPEC-REVIEWER, added to this session's herdr workspace) per the
thinking-level policy. Brief the spec writer to draft the specification for
{ticket_ref}; the reviewer explains it back, gives feedback, and is responsible
for green-lighting it. Iterate until the reviewer signs off, then finalize the
spec. The unique reference {ticket_ref} must be present so the spec can be
identified and paired with the ticket when needed.
```

(The remaining five stock files follow the same spine + per-stage guidance above;
the builder authors them from the Flow.drawio lanes re-expressed in single-ticket
terms. The exact prose is implementation work; this design pins the content
contract, not every word.)

## Resolved decisions

1. **Project prompt directory: `<project_dir>/kanbyte/prompts/` (top-level,
   outside `.kanbyte/`).** Committable with no gitignore change; versioned by the
   project's git; pairs with any project. The `.kanbyte/prompts/` alternative
   would require rewriting the install's ignore strategy (out of scope).
2. **Stock prompts: `kanbyte/prompts/` in the app tree, embedded via
   `include_str!` AND shipped in the payload.** Embedding guarantees the fallback
   in both deployment shapes; payload shipping gives the manual copy door real
   files (the owner's "copy the defaults in" mechanism).
3. **Resolution is uncached.** Prompts are content; the owner's model is
   edit-file → git → next-trigger-uses-it. No restart, no flush-cache. (Differs
   from kanbyte.env's read-once cache deliberately.)
4. **Restore writes stock content INTO the project file** (the file remains),
   matching the owner's "BY COPYING default files into the paths" framing. It is
   not delete-to-fall-through (that stays a manual `git rm` option).
5. **DB path retired in code, table stays inert.** `stage_prompts` + migration
   stay (forward-only, no data loss); store/repository/seeder/event-kind go,
   mirroring the redesign's dead-chain-code decision. The event-kind variant is
   removed outright (reviewer-verified safe — unknown-kind rows are tolerated).
6. **New `prompts:write` scope** (not reusing `settings:write`) — semantic
   precision, symmetry with `prompts:read`, least privilege for agents that brief
   but don't reconfigure.
7. **Settings section is a dedicated pane, not a registry group** — prompts are
   files, not kanbyte.env keys, so they carry no `SettingKey`; the shell renders
   the section alongside registry groups, before Developer. The registry-mechanics
   requirements (shell nav, pane helper text, draft-then-save) are MODIFIED to
   scope them to registry groups and defer dedicated sections to their own
   requirements — the Stage prompts pane saves through the prompts parity
   endpoints with no `config_changed` event (git is the audit trail).
8. **No event for prompt edits.** The project's git history is the audit trail
   (the owner's version-control requirement); the DB version-append event is
   retired, not replaced.
9. **kanbyte.env commit intent is reconciled in wording only.** The settings spec
   + example file move to "no secrets, intended to be committed in user projects";
   the `.kanbyte/` wholesale-ignore default and the installer are untouched
   (committed-config-as-default is a follow-up).
10. **The stock prompts are re-authored for single-ticket lifecycle**, not carried
    over from the chain-era `FLOW_SEED_PROMPTS`; the delivery mapping
    (`execution_prompt_stage`) is unchanged.

## Reviewer resolutions (2026-12-27)

- **O1 (spec-stage draft depth): GREEN AS-IS.** The conditional paragraph ("If
  this change touches how kanbyte's agents are briefed, your spec must account for
  that structure") is the right depth — location + resolution + committability +
  conditional scoping, without over-prescribing every spec. The owner can deepen
  it post-landing through the very doors this change adds.
- **O2 (EventKind retirement): SAFE TO REMOVE.** `event_kind_from_stored` returns
  `None` for unknown kinds (unit-tested) and History serves raw `StoredEvent`
  rows, so legacy rows keep rendering. Task 1.5 resolves to "remove the variant";
  no deprecation needed.