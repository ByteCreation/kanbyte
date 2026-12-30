# HANDOFF — kanbyte state snapshot + next-session TODO

**Recorded 2026-12-24 at session close; REFRESHED 2026-12-24 after the
redesign-single-ticket-lifecycle landing (`868136c`); AMENDED 2026-12-27
(add-stage-prompt-files landed `ea03d4a`; refine-settings-ux-and-prompt-variables
package `686aa90` + implementation `1c72178` landed; refine-settings-prompts-and-stage-models
package `9207451` + implementation `a0a1005` landed; design-system package
`3cd61f5` + implementation `a7bddbf` + §9 correction `c38460b` landed; branding
package `b7b1a37` + implementation `28df5e3` landed; settings-polish package `27c181f` +
implementation `7c19823` landed; AMENDED 2026-12-29 (logo-redesign correction round: spec `8fbeea6` + implementation `4fd508e` landed — the owner-signed-off Inter-outlined Kb mini mark replaces the rejected geometric monogram; dev :8000 restarted post-reboot, PID 203962, all four favicon assets served current); SECOND logo round AMENDED 2026-12-29 — §9 header brand mark + favicon fidelity conformance landed: `ba753a2` (favicon fidelity: thin pill underline + opsz-32 Inter cut conforming the Kb mini to the sign-off) + `2e8bcaf` (§9 header FULL-wordmark inline-SVG `BrandLogo` on Board + Settings — the top bar now carries the approved logo, h1 text pins survive via sr-only); immediate-save settings round LANDED: spec fold `ae8454a` + implementation `68c58ef` (immediate save + ~1s debounce + per-field green/red feedback; sticky Save/Cancel bar removed; theme applies without refresh); model-retry round LANDED: spec `16252d9` + implementation `ce40b7d` (refresh icon + amber status-code error + retry on settings model dropdowns); fade round LANDED: spec `ae66835` + implementation `99109db` (success feedback fades ~3s, error RED persists); AMENDED 2026-12-29 (owner testing-feedback batch — Task B F1 correction rounds landed `7b0e229` (spec-only); design-consistency remediation (Task A) landed `e219372` (token conformance + e2e hygiene + checklist row 29; the §6.3 INFO-line attribution fix rode along); enforce-config-dependencies-and-first-start-guidance spec (Task C) landed `e4a28a5` — universal config-dependency enforcement + first-start guidance: amber header indicator, ticket-creation gate, saves→actions generalization, ADDED-only; implementation landed `309ea74` (cargo 451-0, Playwright 83/83 spawn-off, strays 0/0 ×2; dev :8000 redeployed PID 636141, project_dir verified UNSET — the guidance dialog + amber indicator show until the owner sets project_dir); settings take-effect-timing copy cleanup (Task D) green-lit NO-DELTA + landed `e6d3bfa` (+4/-4, 2 files) — 3 theme strings in domain/settings.rs + the api_settings.rs:53 pin; two borderline Settings.tsx strings (:1142 prompts + :2052-2053 footer) resolved KEEP per owner (accurate per-trigger/per-use reads — no change; Task D scope = the REPLACE set only); AMENDED 2026-12-29 (owner testing-feedback
batch E received from the owner's dark-mode test + routed to the spec-writer
lane: (1) EssentialSetupDialog title unreadable in dark mode — the h2 carries no
text color on the dark:bg-zinc-900 card (description has dark:text-zinc-400,
title doesn't); (2) the amber "!" indicator should RE-OPEN the setup dialog
(currently navigates to /settings?section=agent-runtime — Board.tsx:197), with
the localStorage-dismissal wrinkle noted (reopen must clear/bypass
'kanbyte:essential-setup-dismissed'); (3) essential config at the TOP of
Settings + amber "essential, must be filled in" state when unset — registry
group order + Task C's ESSENTIAL/prerequisites() data drive it. Spec-reviewer
GREEN LIGHT received (validate 20/20, 0 warnings; 16 scenarios; descs
473+427+409 under cap; ADDED-only, main untouched; scope call CONFIRMED =
amend the unpromoted delta — a stacked change could not amend req 2's
committed indicator pin; decisions 12-17 confirmed); coordinator gate re-run +
spec amendment committed `605dc52`; builder briefed with the reviewer's notes
(explicit title color is load-bearing — the dialog renders OUTSIDE the board
container; GLOSSARY 6.6 in-place update adjudicated correct; accessible-name
update + e2e 6.5 reopen legs); implementation LANDED `f820aef` (reviewer
GREEN LIGHT, no fold-ins, 4 judgment calls admitted; coordinator gate re-run:
cargo fmt/clippy clean + 451/0 E-gate, npm types/check/build clean, Playwright
86/86 spawn-off, strays 0/0 ×2 — the suite-window +1 session adjudicated as
unrelated owner activity; the suite's spawn attempts failed closed at the shim);
dev :8000 was ABSENT post-brief (reviewer-found, not chased) — RESTARTED onto
the Batch E tree post-commit; project_dir still UNSET for the owner's interface
review — SUPERSEDED: project_dir SET 2026-12-29 per owner directive (see Overnight delegation below).** BATCH F (owner testing-feedback, overnight — owner AFK "you are in charge"): spec amendment green-lit in-lane + committed `08bee09` — Project registry group (project_dir moves Agent runtime → Project; the TOP nav slot rides the LANDED data-driven essential pinning, no new pinning code; refusal-slug agent-runtime→project ripple + e2e legs; Agent runtime pane description needs NO rewording — adjudicated) + cross-platform SERVER-SIDE directory-picker affordance (browser-first REJECTED with reasoning recorded — universal security limitation; Linux zenity/kdialog/yad → macOS osascript choose-folder → Windows PowerShell FolderBrowserDialog; blocking + pending + server-side timeout + graceful cancel; populate NOT auto-save; BOTH inputs; failure ladder = convenience never the only door) + Project-pane info section (docroot / kanbyte.env file tier / <project_dir>/kanbyte/prompts/<stage>.md — three pinned facts, builder wording within them); 26 scenarios, validate 20/20, ADDED-only, full-stack gates. Builder briefed (direct reviewer loop, coordinator-blind); implementation LANDED
`6bc36e3` — reviewer GREEN LIGHT in ONE round (no fold-ins; reviewer independently
re-ran all gates on the uncommitted tree); coordinator gate re-run green: cargo
fmt/clippy `-D warnings`/461-0 E-gate (46 suites incl. the 8 hermetic picker units
+ api_picker feature test), npm types/check/build, Playwright 89/89 spawn-off
(86 baseline + 3 new legs), openspec 20/20, strays 0/0 ×2; dev :8000 REDEPLOYED —
the overnight "systemd unit" had been a TRANSIENT systemd-run scope (gone after the
builder's 00:07 gate window stopped it; no file ever existed), now a PERSISTENT
file-based unit `~/.config/systemd/user/kanbyte-dev.service` (same sh -c env recipe;
NOT enabled at boot — owner decision pending): daemon-reload + start, /up 200,
Project group live in the settings API (project_dir = KB-3, source: file, essential:
true), live_spawn false/default, picker route registered (GET → 405 probe — no
dialog triggered on the owner's display), Batch F bundle served (app-8m4l2VeB.js).
Read this first in any
future kanbyte session. Everything below is committed + pushed; the dev board is
in a fully landed, deployed, verified state. **OVERNIGHT 2026-12-30 (owner AFK,
delegated): Batch F implementation landed `6bc36e3` + redeployed; BOTH live smokes
RAN AND PASSED — Scope A (spawn/naming/lifetime/roster/reconnect/restart) and
Scope B (FULL Brief→Done lifecycle on KB-4, agents autonomous, 12 sessions, 33
min, Done close + 409s verified); strays 0/0 throughout; full report in
"Overnight report 2026-12-30" below; check-in automation deleted at wrap-up.** AMENDED 2026-12-30 (owner returned — blank-slate reset + TWO owner-feedback batches landed): (1) **BLANK-SLATE RESET** (owner-testing cleanup, ~09:53): kanbyte.env wiped, database cleared + re-migrated (23 migrations — `serve` does NOT auto-migrate; `./target/debug/kanbyte migrate --force` is the REQUIRED step after a wipe; the first-start migration re-creates kanbyte.env from `.env`, seeding `live_spawn = true`), KB-1..KB-4 workspaces archived, backup at `/tmp/opencode/kanbyte-reset-backup-20261230/` (1.3M). The overnight delegation's project_dir = KB-3 + the KB-4 Done demo data are SUPERSEDED/wiped. (2) **OWNER-SET project_dir = `/home/adam/work/kanbyte-workspaces/KAN-1`** at 10:00:33 during live testing (owner-created empty non-git dir; NOT a ticket — the design grounding's "overnight smoke set project_dir" attribution was WRONG and is fixed in the enforce-config design.md) — the instance is NOT blank; board empty (tickets []); next minted ref = KB-1; `live_spawn = true` is SEEDED (launching a run spawns real agents — the owner is testing on this instance; warn before anything that launches). (3) **BATCH G LANDED** (owner feedback 2026-12-30: logo nav + New Brief pre-gating): spec `8f1e2fc` (two in-place amendments — enforce-config Req 1's 8th scenario pre-gating ruling + branding "Brand mark navigation" req; spec-reviewer GREEN LIGHT no fold-ins) + implementation `0555512` (builder-reviewer GREEN LIGHT one round, no fold-ins; coordinator gates re-run: npm types/check/build + Playwright **92/92** spawn-off + openspec 20/20, FRONTEND-LED — no .rs, E-gate correctly out; strays 0/0 ×2). The pre-gating: while a ticket-creation prerequisite is unset the dialog opens with an explicit error (mirrors the backend's pinned lowercase wording) + a real link to `/settings?section=project` OUTSIDE the disabled controls, both inputs disabled, Create Brief disabled; the TRIGGER stays clickable (the click reveals the error); the error-on-attempt backstop + backend 422 UNCHANGED; UNIVERSAL prerequisites scope (data-driven off the essential set via `essentialConfigIncomplete`). The nav: `BrandMarkNav` — `<a href="/">` inside the EXISTING h1 on BOTH surfaces; on `/` → `router.reload()` (the RECORDED data-refetch choice, NOT a full browser reload — D10), else → `router.visit('/')`; href stays the no-JS/middle-click fallback; h1 + sr-only "Kanbyte" accessible name + ALL FOUR e2e pins survive UNEDITED. (4) **BATCH 2 LANDED** (owner feedback 2026-12-30: model-retrieval error copy + bounded retry): spec `cd1e726` (surface-model-retrieval-failures amended in place — spec-reviewer GREEN LIGHT no fold-ins) + implementation `08d4223` (builder-reviewer GREEN LIGHT one round, no fold-ins; coordinator gates re-run — FULL-STACK, cargo APPLIES: cargo fmt/clippy `-D warnings`/test **461-0** (46 suites), npm types/check/build, Playwright **96/96** spawn-off, openspec 20/20, strays 0/0 ×2; dev :8000 redeployed — the general copy PROVEN live on the served binary). The spec: ONE general warning for ALL degradation modes — "The model list cannot be retrieved at this time. Refresh the list to try again, or check the OpenCode API URL is valid." (the owner's copy, typo-corrected); the raw error drops from the UI, STAYS in the server log (`tracing::warn!`); the doubled sentence resolved by DROPPING the backend manual-entry clause (the UI suffixes carry it once); RETRY-ON-LANDING — exactly ONE automatic in-place retry after the INITIAL mount fetch fails, the retry never retries itself, no periodic/cascading re-fetch, TERMINAL until the user acts; manual refresh stays UNBOUNDED; settings-page-only (the wizard gets the general copy, NO retry); URL change does NOT auto-refetch (recorded non-goal); the amber error UNCHANGED; pin updates (api_models.rs:113-116 + the lib unit twin mod.rs:755 + settings.spec.ts:1498) = owner-ruling updates, NOT regressions; **MAIN-SPEC :146-149 THEN ("empty FOR THAT DIRECTORY") SUPERSEDED — flagged for the promotion pass** (ADDED-only holds; no MODIFIED delta). (5) **PENDING OWNER INPUT**: (a) the promotion-pass flag (main spec settings :146-149) + the PARKED milestone promotion decision; (b) the smoke-workstream observations (`ae39534`); (c) strays flags — the residue adjudication (the reviewer's probe reads 17/0 overnight KB-3/KB-4 residue; the coordinator's alive-only probe reads **0/0** — all 224 KB-* sessions archived, no herdr KB-* tabs — NO active residue to clean) + the "no NEW strays" rule-wording refinement suggestion; (d) the owner's interface review on :8000 (Batch G + Batch 2 — note: the New Brief gate does NOT show while project_dir = KAN-1 is set; unset it to see the gate); (e) the "refresh homepage" semantics — recorded as a data refetch (`router.reload()`, D10); a one-line change if the owner insists on a full browser reload.

## Overnight delegation (2026-12-29 — owner AFK, "you are in charge")

Owner directive #1 (verbatim): "after this batch of work is done you have the green light to review smokes to make sue they are relevent still for this itteration of the app, then yopu have the green light to run them, and have the green light to validite issues by verifying they are real and then fix them, test edit smokes or create new runs, rerun, keep goin until all is good. reen light for all of it. human afk you are in charge, see you in the morning"

Owner directive #2 (project_dir, verbatim): "if you need to set project path et it to \"/home/adam/work/kanbyte-workspaces/KB-3\" - do not let this block anything you write this config if you need it. human is afk and expects all this work to be compelted autonomuoly over nigh"

Scope of the delegation (effective after Batch F lands + redeploys):

1. **Smoke relevance review** — `LIVE_SMOKE_RUNBOOK.md` + `E2E_FLOW_TEST_PLAN.md` checked against the current app iteration; stale steps updated (smoke-workstream artifacts = coordinator-direct per "test edit smokes or create new runs").
2. **Smoke run** — the runbook's "owner-triggered + owner-present" rule is DELEGATED to the coordinator for this window (the owner's verbatim words supersede it for this run). Scope A first; Scope B at coordinator discretion if A passes cleanly. The ABORT criteria still bind (stray agents after cleanup · session count > estimate +50% · app 500s · agent misbehavior → stop, clean up, morning report). Cleanup is part of the run (A8); runs are never hard-deleted.
3. **Issue loop** — smoke-found issues validated as REAL (reproduced) before fixing; fix; edit/create smoke runs; re-run; iterate until good. Product-code fixes ride the lane pipeline per the standing rules; small no-delta-class fixes may land directly per the `bc123a1`/`869fd2c` precedent with the delegation recorded in the commit.
4. **project_dir — SET per owner directive #2**: `/home/adam/work/kanbyte-workspaces/KB-3` (KB-3/work created mirroring the KB-1/KB-2 convention). Written to the kanbyte.env file tier (gitignored; "write this config if you need it") + the server restarted to pick it up (PID 890008, /up 200; the settings API resolves it `source: file`, `essential: true`; the board prop reads `essentialConfigIncomplete: false` → the guidance dialog + amber indicator are retired now that the essential config is complete — correct UX). The runbook precondition-6 hard gate is SATISFIED. The owner can clear/re-set it via the UI in the morning.
5. **Overnight auth bootstrap**: `KANBYTE_SEED_TOKEN` generated (openssl rand -hex 24) → the serve env + `/tmp/opencode/kanbyte-seed-token` (600; env-only, never committed — N2 hygiene). `OPENCODE_PASSWORD` re-derived from `~/.config/opencode/service.json` into the serve env at each restart. **EVERY future restart tonight MUST carry both envs** — now handled BY the unit: `systemctl --user restart kanbyte-dev` (the unit's sh -c reads both envs at start; NEVER `pkill -f`; fallback if the unit is ever missing: `kill $(pgrep -x kanbyte)` → `setsid nohup env SERVER_HOST=0.0.0.0 KANBYTE_SEED_TOKEN="$(cat /tmp/opencode/kanbyte-seed-token)" OPENCODE_PASSWORD="$(jq -r .password ~/.config/opencode/service.json)" ./target/debug/kanbyte serve`). The app-root `.env` (2336 bytes, Dec 21) exists and the server reads it (DB etc.); `config/.env` does NOT exist on this host (the DEPLOYMENT.md mention is aspirational — secrets are env-only).
6. **Promotion stays PARKED** — the owner-gated milestone decision is NOT covered by this delegation (the owner's words scope to the smoke workstream). Never promote unprompted.

## Overnight report 2026-12-30 (owner AFK — delegated run; coordinator = this session)

**Landed + pushed** (full chain): Batch F spec `08bee09` → implementation
`6bc36e3` (reviewer GREEN LIGHT one round, no fold-ins; coordinator gates re-run
green: cargo fmt/clippy `-D warnings`/461-0, npm types/check/build, Playwright
89/89 spawn-off, openspec 20/20, strays 0/0 ×2) → HANDOFF `8143492` → runbook
relevance review `4c4f4a9` → runbook string-encoding note `cc6cbce` → this
report. **Dev :8000 redeployed + verified**: the overnight "systemd unit" turned
out to be a TRANSIENT systemd-run scope (gone after the builder's 00:07 gate
window stopped it — no file ever existed); replaced with a PERSISTENT file-based
unit `~/.config/systemd/user/kanbyte-dev.service` (same sh -c env recipe; NOT
enabled at boot — owner decision pending). Restart = `systemctl --user restart
kanbyte-dev`. Live-verified post-deploy: Project group in the settings API
(project_dir = KB-3, essential, file tier), picker route registered (405 probe —
no dialog triggered), Batch F bundle served.

**Scope A live smoke — PASS** (00:25–00:35, KB-3): A1-A8 all green — gate flip;
brief mint + lifetime spawn + rename-acceptance; BRIEF-REVIEWER roster; green
light + prompt delivery (agent reasoning confirmed the docroot steering);
create-spec in-place + roster swap; reconnect (tab restored, idempotent retry,
no duplicate events); restart (D8 name reuse, old run stays); cleanup (ticket
soft-deleted, 5 sessions archived, workspace closed, gate back to default,
strays 0/0, porcelain 0, run rows stay as soft history). 5 sessions (est 5-8).
Verdict table: `/tmp/opencode/scope-a-verdicts.md`.

**Scope B live smoke — PASS** (00:37–01:10, KB-4, 33 min vs the 1-2 h estimate):
FULL Brief→Done lifecycle on ONE ticket, **driven autonomously by the agents**
(stage prompts record progression through the API; coordinator supervised +
polled). Spec authored + committed in the workspace (142 lines) + SPEC-REVIEWER
GREEN LIGHT one-round; 4 todos tasked out (TASK-REVIEWER GREEN LIGHT); execution
built `smoke_b.py` + `test_smoke_b.py` (4/4 todos, executor self-verified D1);
Review stage **advanced with zero findings** (natural issuance — rework door
correctly not seeded); Test stage 5/5 todos (banner/version/unknown-flag/suite/
D1-hygiene legs); **Done close at 01:10:46** — TEST roster archived at close,
`owning_session_archived`, workspace closed, **ALL actions 409** (×5 verified).
12 sessions (est 12-20), 69 events (seq 82-150), workspace git 5-commit audit
trail, kanbyte repo porcelain 0 before AND after. Verdict table:
`/tmp/opencode/scope-b-verdicts.md`. KB-4 left as **Done demo data** (owner may
soft-delete).

**Issue loop — one REAL issue found + fixed**: settings PUT values are STRING-
encoded (`{"value": "true"}`; boolean 422s — reproduced; runbook amended
`cc6cbce`). Everything else below is an OBSERVATION for owner adjudication, not
a smoke failure:

1. **Archived roster runs stay `status: active`** + the minute-sweep would stall
   and REGENERATE them on a green-lit ticket (recovery skips only Pending/Done).
   Sweep is OFF on dev (owner rule) so it cannot fire; code-read finding, not
   smoke-verified. Candidate: mark archived-roster runs Completed at archive, or
   sweep-skip runs whose sub-agent is archived. → lane pipeline if owner wants
   the fix.
2. **Stage-trigger ownership is unpinned in the prompts** — the lifetime agent
   drove create-tasks itself after spec sign-off ("finalize the spec" read as
   "advance"); correct state every time, but the prompts never say WHO drives
   each trigger. Candidate prompt-clarity follow-up.
3. **Soft-archive does not kill in-flight turns** — the KB-3 SPEC-WRITER (archived
   ~00:33) finished its turn ~00:54 and wrote a 28 KB spec doc into the KB-3
   workspace (it even documented the run + noticed KB-4). Moved to
   `KB-3/work/specs/` (conformance; it landed outside `work/`). No live strays;
   sessions all stopped. Worth knowing: cleanup can't guarantee zero post-
   cleanup writes.
4. **Unidentified /health prober** hits :8000 every ~2 s (404 — the app serves
   /up). Pre-existing, harmless. Identify in the morning.
5. **Launch-menu-through-UI leg deferred to the owner** (2-min demo-day item):
   the agents drove the whole walk through the API door; the WebUI door is proven
   by the 89/89 Playwright suite but a live UI click on a live ticket wasn't
   exercised overnight (would have needed another ticket + scripted browser).
6. **Runbook cost table** could come down (Scope B: 33 min actual vs 1-2 h est).

**Needs the owner**: (a) one-time review of the Batch F interface (Project pane +
picker button — the picker spawns a NATIVE dialog on the SERVER HOST's display;
local-browsing premise); (b) adjudicate observation 1 (sweep vs archived runs);
(c) identify the /health prober; (d) KB-4 demo data — keep or soft-delete;
(e) decide whether the persistent dev unit should enable at boot (currently NO);
(f) the deferred UI launch-menu demo. **Promotion stays PARKED** (owner-gated).

**End state**: HEAD = this report's commit (pushed); dev server UP under the
persistent unit (/up 200); live_spawn false/default; strays 0/0; board = KB-1/2/3
inactive + KB-4 Done; check-in automation DELETED (check-ins stop).

## Current state (all verified at refresh)

- **Head**: `f820aef` (the spec lane commits concurrently — ALWAYS
  `git fetch` + re-check head before committing/merging; push pending re-verify). Since the `868136c`
  build: docs-only `7f39410` (runbook re-anchor) + `948f62b` (HANDOFF corrections)
  + package `451b259` + implementation `ea03d4a` (first code commit since the
  redesign) + HANDOFF `5c29af8` + refine package `686aa90` + implementation
  `1c72178` (the owner's 5-item settings-UX batch) + HANDOFF `ce1a789` +
  stage-models package `9207451` + HANDOFF `ff3d5b1` + implementation `a0a1005`
  (the owner's second 5-item batch + the Agent-label fold-in) + HANDOFF `c8849f9`
  + design-system package `3cd61f5` + HANDOFF `b26201b` + implementation
  `a7bddbf` (the owner's UI/UX design-system directive) + HANDOFF `0146fa7`
  + correction round `58642de` + fold `f419d7f` + §9 correction round
  `c38460b` (D4b theme-toggle revert + D9 disabled-Save legibility) + HANDOFF
  `2641fab` + branding package `b7b1a37` + **implementation `28df5e3`** (the
  owner's brand directive: KanByte → Kanbyte + Kb monogram + favicon) + HANDOFF `3231548` + D3 fold `4f71143` (branding design.md completeness + {EM} defect fix) + settings-polish package `27c181f` + **implementation `7c19823`** (the owner's five-item settings UI polish) + logo-redesign correction spec `8fbeea6` + **implementation `4fd508e`** (the owner's signed-off Inter logo, replacing the geometric monogram). This
  HANDOFF amendment follows as the next docs commit (the `6f2c5ad` pattern: the
  snapshot records the head, not its own commit).
- **Promotion pass already happened**: `7649642` promoted the 21-change stack
  into the 10 main specs and archived all 21 (`openspec/changes/archive/` is
  NON-empty). The earlier "ADDED-ONLY stacking / archive intentionally EMPTY"
  note predated it. Promotion/archiving remains an owner-gated milestone
  decision — never unprompted; the next candidate is redesign-single-ticket-lifecycle.
- **Seven active changes** (`openspec/changes/`): **redesign-single-ticket-lifecycle**
  (package `7f1d5d2` + implementation `868136c`; tasks **47/47 checked** — do NOT
  promote/archive without a deliberate owner decision), **add-stage-prompt-files**
  (package `451b259` + implementation `ea03d4a`; tasks **25/25 checked**; builder
  Reviewer GREEN LIGHT + coordinator gate re-run at commit),
  **refine-settings-ux-and-prompt-variables** (package `686aa90` +
  implementation `1c72178`; tasks **24/24 checked**; the owner's first 5-item
  user-testing batch), and **refine-settings-prompts-and-stage-models** (package
  `9207451` + implementation `a0a1005`; tasks **29/29 checked** + the
  owner-directed "Agent"-label fold-in (no-delta per the bc123a1/869fd2c
  precedent); builder Reviewer GREEN LIGHT — all eight judgment calls + the
  fold-in admitted, no fold-ins — + coordinator gate re-run at commit: cargo
  446/0, Playwright 63, strays 0/0 ×2; the owner's second 5-item batch:
  "Default model" label, per-stage model selector + spawn-chain top tier,
  frontmatter md persistence, "Prompts" rename, settings-header Live
  indicator), and **establish-design-system-and-ui-consistency** (package
  `3cd61f5` + implementation `a7bddbf` + §9 correction round `c38460b`; tasks
  **38/38 checked**; SPEC-REVIEWER GREEN LIGHT (R1 correction applied +
  verified; cap-forced trim approved) — + builder Reviewer GREEN LIGHT twice
  (18 judgment calls for the main landing; 6 for §9), no fold-ins — +
  coordinator gate re-runs at both commits (cargo 446/0; Playwright 68 then
  69; strays 0/0 ×2 each). §9 = the owner's post-landing feedback round:
  D4b theme-toggle REVERT to the sun/moon aria-pressed icon button (owner's
  SECOND ruling — CONVERT tested then reversed; board-ui delta DROPPED;
  switches scope to booleans only) + D9 disabled-Save legibility (the
  owner's "no save button" report: primary-disabled token at FULL opacity,
  system-wide solid-fills-never-blend rule). The owner's UI/UX design-system
  directive: one component system (ui/ primitives), semantic colour tokens
  (blue=primary/save), unified destructive treatment + ConfirmPopup across
  all three forms, on/off → switches (BOOLEAN settings; the theme toggle
  REVERTS to the icon button per the owner's second D4b ruling), both themes
  systematic + Error.tsx dark-mode fix, HCI-grounded; presentation-only,
  E-gate OUT, validate 15/15), and **normalize-brand-name-and-add-logo**
  (package `b7b1a37` + implementation `28df5e3`; tasks **28/28 checked**;
  SPEC-REVIEWER UNCONDITIONAL GREEN LIGHT — R1 + the coordinator's
  extended-surface addendum applied + confirmed (tickets.rs:148 RENAME —
  free-text event content, not a parsed channel; E-gate OUT holds) — +
  builder Reviewer GREEN LIGHT, all eleven judgment calls admitted, no
  fold-ins — + coordinator gate re-run at commit: cargo 446/0, Playwright
  70, strays 0/0 ×2. The owner's brand directive: KanByte → Kanbyte across
  every display surface (headers, page titles, dialog copy, session titles
  → "KB-7 Kanbyte", CLI, docs, specs) + the "Kb" brand-abbreviation + a
  hand-authored geometric "Kb" monogram (SVG + 32x32 PNG + apple-touch-icon
  links in the head; favicon.ico REPLACED with the Kb mark at 16/32/48; NO
  header mark — favicon-only scope). SUPERSEDED 2026-12-29: the geometric monogram was rejected by the owner as childish; the correction round (spec `8fbeea6` + implementation `4fd508e`) replaces it with the signed-off Inter design — full wordmark "Kanbyte" (Kan 700 / byte 300, single ink, no monogram/bar) + mini "Kb" (K 700 / b 300 + one #2563eb accent bar), theme-aware ink (#191C1F light / #E8E6E1 dark), outlined vector paths, crisp 16/32/48; favicon-only scope held; app.html icon links unchanged; gate: validate 17/17, Playwright 70/70, strays 0/0 ×2, zero src/. EXCLUSIONS held: the "KanByte agent"
  event actor (wire identifier — byte-identical, empty diffs on all four
  wire files), all KANBYTE_* env identifiers (counts match HEAD; the flagged
  transient sed incident fully reversed), the KB- ticket prefix. Src
  touched → cargo gates required + green; the reviewer's restart during its
  gate run put the branded binary on dev (PID 2584145, served head carries
  the icon links); the post-commit close-out is a no-op restart (verify +
  record only). validate 16/16). **The seventh — refine-settings-discoverability-and-legibility**
   (package `27c181f` + implementation `7c19823`; tasks **26/26 checked**;
   SPEC-REVIEWER GREEN LIGHT with the R1 correction — the `secondary danger`
   trigger mechanism was a NO-OP (Button.tsx:125 collapses ghost+secondary into
   the borderless DANGER_GHOST), corrected to an explicit border/fill — + the
   five-item package confirmed after the Switch fold-in; + builder Reviewer GREEN
   LIGHT, all eight judgment calls admitted, no fold-ins — + coordinator gate
   re-run at commit: npm types/check/build, Playwright 70/0 spawn-off, openspec
   17/17, strays 0/0 ×2, zero .rs (E-gate OUT — frontend-only, cargo NOT
   required). The owner's five-item settings UI polish: (1) the sticky Save/Cancel
   action bar moves bottom → TOP (sticky-top, content-area, under the header — the
   "too easy to miss" fix); (2+3) the ConfirmPopup labelled triggers (Restore
   default + Clear override + AgentRemove) get a button-shaped treatment
   (ConfirmPopup-local `danger-border`; the board red-X icon stays compact; the
   confirm stays solid red — one red scale); (4) the filter-match highlight gets
   an amber border + stronger fill (light+dark — the too-subtle `amber-950/30`
   dark replaced) so the result reads as prominently as the nav; (5) the Switch
   restyles off the iOS pill to a bordered rounded-rect track (on=primary /
   off=zinc preserved; the full a11y contract + D8 draft behaviour + the same PUT
   untouched). GLOSSARY add-only supersession note on "Destructive treatment".
   Frontend-only — NO restart (PID 2584145 keeps serving; the served bundle
   verified current headlessly: action-bar-at-top + restyled Switch + bordered
   filter highlight + D9 disabled-Save no-regress all confirmed).
  Promotion order is STRICT: redesign →
  add-stage-prompt-files → refine-settings-ux → stage-models → design-system →
  branding → settings-polish (each stacks on the
  prior's wording) — all owner-gated (TODO #4). OPEN ITEM for the owner
  (non-blocking): the general "settings → md" migration is OUT of scope (would
  contradict `d15332a`) — recorded in the proposal, never unprompted.
- **Landed since the 2026-12-22 close** (`e3d634a` → `d11d89e`): the settings-UX
  arc (add-developer-section-deep-links `bd0e14a` + restructure-settings-rows
  `55417dd` + add-settings-header-controls `04d1baa` + owner-directed no-delta
  fixes `eb5b7b6`/`bc123a1`) → **add-in-project-mode** (`cd062be` — the
  `.kanbyte/` vendored deployment, two-mode support) → **add-file-driven-config**
  (`d15332a` — kanbyte.env file-tier settings as the single source of truth; the
  db-override layer + settings env tier RETIRED; first-start wizard + one-shot
  migration; OpenCode model discovery; `project_dir`) → owner-directed
  **KANBYTE_ENV rename** (`869fd2c` — `KANBYTE_CONF` → `KANBYTE_ENV`, clean break,
  no compat alias) → **docs alignment** (`d11d89e` — DEPLOYMENT container section
  to file-tier semantics, `.env.example` settings keys annotated as first-start
  seed sources, the `KANBYTE_ENV` compose passthrough + the volume-persistence
  answer).
- **Landed in the redesign arc (2026-12-24, after the promotion pass)**:
  **redesign-single-ticket-lifecycle** — `7f1d5d2` (package: 32 deltas / 6
  capabilities) + `868136c` (implementation, 67 files): one ticket KB-1 advances
  Brief→Spec→Tasks→Review→Test→Done IN PLACE on one unique ref; lifetime
  `{ref} Kanbyte` agent (fixed at acceptance, no per-stage rename) +
  `{ref} {Stage} {ROLE}` rosters; one herdr workspace (open at Brief, closed at
  Done); `Closed` status dropped (Done terminal); dead chain Rust deleted
  (`ticket_edges` table + migration stay, rows inert); `TicketClosed` /
  `ReworkTicketCreated` event kinds retired; two forward-only migrations
  (artifacts unique `(ticket_reference, stage)`; tickets rebuild without
  `closed`) applied to dev via explicit `migrate --force`; work routing per
  owner directive (spec → SPEC-WRITER, execution → TASK-EXECUTOR); respawn
  archival fix (`.find`→`.rfind`). Review trail: spec lane unconditional green
  → Builder Reviewer GREEN LIGHT → coordinator gate re-run + commit.
- **File-tier landscape**: settings live in `kanbyte.env` (flat `key = value`;
  CWD-relative discovery — `kanbyte/kanbyte.env` active-dev, `.kanbyte/kanbyte.env`
  in-project); the `KANBYTE_ENV` env var overrides the path (test infra +
  containers; renamed from `KANBYTE_CONF` per the owner, 2026-12-24 — clean break);
  secrets (`OPENCODE_PASSWORD`, `KANBYTE_SEED_TOKEN`) stay env-only, never served,
  never seeded. The one-shot first-load migration seeds the file from db overrides
  (db wins) + the process-env settings keys (empties skipped, booleans normalized)
  — **the dev instance seeded 2026-12-24: 3 keys (`opencode_api_url`,
  `opencode_model`, `theme = dark`), no secrets, no wizard redirect —
  `live_spawn` NOT seeded (resolves to the built-in default `false`;
  verified 2026-12-27 post-boot)**. The deferred spawn-time workspace-injection TODO is
  RESOLVED by `project_dir` (the production docroot rides the connection header;
  D1 test-output isolation unchanged — `E2E_FF_WS_BASE`/workspaces stand).
- **Gates at refresh**: cargo **425/0** · validate **12/12** (10 main specs +
  2 active changes) · Playwright **53/53** (spawn-off) ·
  fmt/clippy/types/check/build clean · strays 0/0 — all re-verified 2026-12-27
  at the `ea03d4a` implementation commit (coordinator gate re-run: 44 cargo
  result-lines incl. the parity E-gate; strays 0/0 before AND after). (Historical `ea03d4a` record — the CURRENT committed baseline lives in the active-changes bullet: cargo 428/0 + validate 14/14 at `1c72178`/`9207451`.) — and the OpenCode baseline is
  NOW truly clean: the 92 historical `KB-*` sessions (Dec-22 live-leg era,
  `/home/adam` project) were bulk SOFT-ARCHIVED with owner sign-off (2026-12-24;
  PATCH `archived:true`, never hard-delete) — future stray probes should read 0,
  not 92. (Re-confirmed 0/0 before AND after the redesign gate re-run.)
- **Dev server**: redeployed 2026-12-24 **14:44** onto the single-ticket binary
  (both forward-only migrations applied via explicit
  `migrate --force` — **`serve` does NOT auto-migrate**; status CHECK now
  `pending/green-lit/in-progress/done/inactive`; `artifacts_ticket_reference_stage_unique`
  + `tickets_reference_unique` present; data preserved: 2 tickets / 3 edges /
  1 legacy `ticket_closed` event row). **Restarted 2026-12-27 10:17 (PID 456789) onto the add-stage-prompt-files tree** — Builder Reviewer restart per the documented procedure; binary newer than every .rs (`find -newer` verified); current tree serving (new prompts routes live — versions route 404 confirmed); no new migration in the change (stage_prompts table inert); scheduler sweep stays OFF; OpenCode :49374 + herdr up; strays 0/0 at the commit gates. **Restarted AGAIN 2026-12-27 ~12:00 (PID 889167) onto the refine-settings-ux-and-prompt-variables tree** — the Builder Reviewer found the 10:17 binary stale (predating the 11:46 build) and restarted per the documented procedure. Coordinator-verified post-commit (`1c72178`): binary newer than every .rs; `public/build` rebuilt 12:06 (the gate's `npm run build`) and the RUNNING server serves the new Settings chunk with the new markers (curl-verified — assets are served from disk under `/build/`, so the rebuild is live with NO further restart); no new migration in the change (`migrate --force` would be a no-op); scheduler sweep stays OFF; strays 0/0 at the commit gates. The earlier 09:38
  redeploy seeded `kanbyte/kanbyte.env` — 3 keys, no secrets, ROOT 200 with NO
  `/setup` redirect.
  **Current serving state (2026-12-27, post-settings-polish `7c19823`)**: PID
   2584145 (the branded binary — the Builder Reviewer restarted it during the
   branding gate run) serves dev :8000. The settings-polish landing is
   FRONTEND-ONLY — NO restart (the gate's `npm run build` refreshed
   `public/build`; assets serve from disk under `/build/`, so the rebuild is
   live). Served bundle verified current headlessly: action bar sticky-TOP
   (y=85) + restyled Switch (4px rounded-rect + 1px border, off the iOS pill) +
   bordered filter-match highlight + D9 disabled-Save no-regress; /up +
   /api/board 200. Zero .rs / migrations; scheduler sweep OFF; live_spawn
   unflipped (source: default); strays 0/0 at the commit gates.
   Restart pattern (NEVER `pkill -f`): `pgrep -x kanbyte` → `kill <pid>` →
  `setsid nohup env SERVER_HOST=0.0.0.0 ./target/debug/kanbyte serve > /tmp/opencode/kanbyte-dev.log 2>&1 &`.
  The scheduler sweep is NOT running on dev — do NOT start it without owner
  approval (R7 stall-recovery could respawn agents).
- **Live-leg evidence ACCEPTED by the owner** (2026-12-22, recorded in
  `docs/E2E_FLOW_TEST_PLAN.md` §7): 8/9, the miss is the timebox artifact; D5
  contract verified 4/4 against real agents' output; no investigation.

## TODO — next kanbyte session (in priority order)

### 1. LIVE smoke, Scope A — THE standing TODO (owner-triggered)

The last unproven path combination: dev-server instance + the real OpenCode server
+ real herdr + the live-spawn gate ON. The runbook **`docs/LIVE_SMOKE_RUNBOOK.md`**
is RE-ANCHORED to the single-ticket model (2026-12-24, post-`868136c`): lifetime
`KB-<n> Kanbyte` fixed at acceptance, in-place stage advance (no successor
generation), Done-close archives the owning session — re-verify expectations at
run time (residue R6 done). WAIT for the
owner's explicit "go" — it is cost-bearing (~5–8 real LLM sessions, 10–20 min) and
requires the owner present to adjudicate (standing rule: owner-triggered +
owner-present, never unsupervised). The old blocker (dev :8000 ran the pre-file-tier
binary) is CLEARED — the redeploy landed 2026-12-24. Execution: baseline strays 0/0
(now truly clean) → provision token (`tickets:write` + `settings:write` +
`agents:write`) → `PUT /api/settings/live_spawn` true (FILE tier — `GET
/api/settings` shows `source: file`; no restart. NOTE: the dev `kanbyte.env`
does NOT carry `live_spawn` (3 keys; verified 2026-12-27) — it resolves to the
built-in default `false`, so A2 is a REAL flip, not a confirmation; A8's
`DELETE` drops it back to `source: default` — PUT it back or edit the file if
live spawn should stay ON after the smoke) → walk A3–A7 (brief → lifetime
agent `KB-<n> Kanbyte` + BRIEF roster → green light → create-spec → reconnect
test → restart test) → cleanup A8 (soft-delete the test ticket, soft-archive EVERY
created session, close the herdr workspace by label, `DELETE /api/settings/live_spawn`,
stray probe 0/0) → report per-step verdicts + actual session cost. Runs are never
hard-deleted (soft history). Abort criteria are in the runbook. Scope B (full
Brief→Done lifecycle on ONE ticket, ~12–20 sessions) is a demo-day exercise — only
after Scope A passes and only with the owner.

### 2. Demo-prep (when the owner wants a demo)

- **Orphaned dev-board runs** (38 orphaned active runs / 28 tickets — the owner's
  call parked since before this arc): recommendation recorded + FOLLOWED = leave
  as-is (they're inert; sweep off; 0 alive sessions). If a clean board is needed
  for demo: write a one-shot ADDITIVE soft-stamp script (orphans → `Completed` +
  a note event, NO deletes) and run it with explicit owner sign-off.
- **Seed-script promotion**: `e2e/seed.mjs` works where needed; promote (runbook
  entry or a `laravel` command) only if repeatable dev-board seeding is wanted.
- Possibly the Scope B full-chain smoke as the demo centerpiece.

### 3. add-stage-prompt-files implementation — LANDED 2026-12-27 (`ea03d4a`)

DONE: owner-triggered; builder lane executed 25/25 tasks; builder diff
review + Builder Reviewer GREEN LIGHT (one docs-only fold-in: GLOSSARY
L199 "deliver their stage prompt" — applied + independently verified, no
re-review); coordinator gate re-run all green at commit (fmt/clippy
clean · cargo 425/0 · npm types/check/build · Playwright 53 spawn-off ·
openspec 12/12 · strays 0/0 ×2). Package `451b259` + implementation
`ea03d4a` (46 files, +1690/−804). Dev :8000 already serving the tree
(reviewer restart 10:17) — no redeploy needed. Promotion still ordered
BEHIND redesign-single-ticket-lifecycle (TODO #4, owner-gated).

### 4. Milestone-time (only if/when the owner green-lights)

- **Spec promotion / archiving pass**: a deliberate decision — the 21-change
  stack was promoted + archived at `7649642`; remaining candidates in STRICT
  order: **redesign-single-ticket-lifecycle** FIRST (merge its 6 delta specs
  into main + archive the change; fold in the `owning_session_archived`
  history-delta one-liner if the history delta is reopened — residue R4),
  THEN **add-stage-prompt-files** (package `451b259` + implementation
  `ea03d4a`, 25/25; its agent-integration + history MODIFIEDs stack on the
  redesign's reworded text — it cannot promote first), THEN
  **refine-settings-ux-and-prompt-variables** (package `686aa90` +
  implementation `1c72178`; its settings delta MODIFIES the requirement
  add-stage-prompt-files added in its own settings delta — third in the order),
  THEN **refine-settings-prompts-and-stage-models** (package `9207451` +
  implementation `a0a1005`; its settings delta triple-stacks on the same
  requirement lineage — fourth in the order), THEN
  **establish-design-system-and-ui-consistency** (package `3cd61f5` +
  implementation `a7bddbf` + §9 correction `c38460b`; presentation-only — its "Draft-then-save editing" MODIFIED is a
  triple-stack on the same lineage, its other two settings MODIFIEDs sit on
  clean bases; the board-ui delta DROPPED per the D4b reversal; fifth in the
  order), THEN **normalize-brand-name-and-add-logo** (package `b7b1a37` +
  implementation `28df5e3`; a NEW branding capability, ADDED-only — no
  MODIFIEDs, clean base; sixth in the order), THEN **refine-settings-discoverability-and-legibility**
   (package `27c181f` + implementation `7c19823`; frontend-only, E-gate OUT — its
   ONE MODIFIED targets the design-system "Destructive actions" requirement (the
   button-shaped-trigger clause), stacking on design-system (promotes after it);
   the action-bar placement + filter prominence + Switch restyle are design-level
   (no delta); seventh/last in the order). Never do it unprompted.
- **Ticket-content-edit follow-up** (add-agent-registry D4 pushback): spec as a
  small change only if the UX gap bites.
- **Known cosmetic items** (park unless they bite): `agent-registry.spec.ts`
  deletes its agent after assigning it, so settings-spec cleanups need lenient
  `.catch()` restores; click-through-checklist row 29's structural description
  predates add-file-driven-config (the stale "db override" wording was fixed in
  `d11d89e`, but the row lacks the source-badge/flush-button mention — the e2e
  suite covers those; a full row-29 refresh is optional).

## Future-change residue (recorded 2026-12-24; nothing gates the redesign landing)

- **R1** (`opencode.rs` doc comments): `src/domain/opencode.rs:4/:78` still
  describe acceptance as renaming the session to `<REF> <very short title>`
  (stale; the single-ticket model names it `{ref} Kanbyte` at acceptance with
  no per-stage rename). Pre-existing residue, untouched by the redesign.
- **R2** (seed prompts): CLOSED by `ea03d4a` — the DB seed tier was retired
  outright (`FLOW_SEED_PROMPTS` + `kanbyte:seed-prompts` + the store are gone;
  the chain-era seed TEXT no longer exists). The stock md prompts at
  `kanbyte/prompts/` are the single source; `src/application/stage_prompts.rs`
  is now the file resolver (project file → stock fallback, uncached).
- **R3** (run.sh comment): `e2e/full-flow/run.sh` exit-loop comment says "a
  skipped gate is allowed" but the loop requires `GATE=PASS` (pre-existing;
  surfaced by the reviewer's `E2E_FF_SKIP_GATE=1` run).
- **R4** (history-delta gap): the redesign's history-and-event-log delta omits
  `owning_session_archived` from its mandated-event list (the agent-integration
  delta + main "Terminal archival is audited" mandate it). Pre-existing omission;
  the natural one-line add is at the redesign promotion (TODO #4).
- **R5** (proposal polish): the redesign proposal's scenario "Execution work goes
  to the builder" should read "…TASK-EXECUTOR" + a Brief-exception note (deferred
  as non-gating; the implementation followed the authoritative roster mapping).
- **R6** (cross-ref): LIVE_SMOKE_RUNBOOK re-anchored to the single-ticket model
  (2026-12-24) — DONE; re-verify expectations at run time.
- **R7** (`prompts-init --force` vs frontmatter): `src/console/prompts_init.rs
  --force` writes bare stock content via `std::fs::write` — NO frontmatter
  preservation, inconsistent with the F3-i content-only-restore convention (the
  stage-models change `9207451`: Restore preserves the stage's `model:`
  frontmatter). Surfaced by the builder during the stage-models implementation
  (2026-12-27) — OUT of that change's task list; the coder correctly left it
  untouched (no scope expansion). FOLLOW-UP CANDIDATE (owner direction or a
  future change): align `prompts-init --force` with the content-only-restore
  convention (preserve a stage's `model:` frontmatter across the overwrite).
- **R8** (Inertia progress-bar colour): `resources/js/app.tsx:7` sets the
  page-transition progress bar to a hardcoded `#F53003` — pre-existing,
  untouched by the design-system landing (`a7bddbf`; the builder's "zero
  hardcoded hex" claim covers the UI surface — app.tsx is infrastructure,
  empty diff). Under the new semantic palette it could arguably use the
  primary token (H1 — visibility of system status). FOLLOW-UP CANDIDATE
  (owner direction or a future change): tokenize the progress-bar colour.

## Standing rules (binding — full history in the commit messages)

- **NO live agents as a side effect of testing.** Playwright always spawn-off
  (`KANBYTE_LIVE_SPAWN ??= 'false'` guard in playwright.config.ts); the full-flow
  suite's gate-on applies ONLY to its own isolated instance; herdr tests hermetic
  (shim/fakes/dead `HERDR_BIN`) — never touch the owner's real workspaces/tabs.
  Stray counts 0/0 before AND after every test run (herdr `KB-*` tabs + OpenCode
  `KB-*` alive sessions; password `~/.config/opencode/service.json`, basic auth
  `opencode:<pw>` vs `http://127.0.0.1:49374/api/session`, alive = no
  `time.archived`; pagination via `cursor.next`).
- **Coders don't commit to main** — the parent reviews, re-runs gates, commits +
  pushes. Additive commits only. Owner-directed no-delta renames/fixes may land
  directly (the `bc123a1`/`869fd2c` precedent).
- **The builder↔reviewer review loop is DIRECT, MANDATORY, and coordinator-blind**
  (owner directive 2026-12-29 — BINDING for ALL build tasks): the builder
  (`ses_d5c422f46ffeBeBdjtfsIr265H`) and its builder-reviewer
  (`ses_d5c41ae38ffeMO4ZM6iOH5aut1`) message EACH OTHER directly via the opencode
  api — the reviewer sends its feedback / required actions to the builder, the
  builder actions the changes and messages the reviewer back, and they LOOP until
  every reviewer action is complete and the reviewer issues the GREEN LIGHT. Only
  then does the builder close out to the coordinator. The coordinator does NOT
  mediate this loop and NEVER commits a build task without the reviewer's
  green-light verdict copied to it (rule-2 routing). Every builder brief states
  this expectation explicitly.
- **Settlements/rulings POST to ALL affected lanes with an ack-before-acting
  protocol** — a lane does not act on a ruling until it has acked (the cross-fire
  lesson of the 2026-12-24 arc).
- **`openspec validate --all --strict` green** on any artifact change (currently
  17/17 = 10 main specs + 7 active changes). GLOSSARY **ADD-ONLY** (supersession
  entries added; existing definitions untouched — owner-approved precision-fix
  exceptions kept: the "Live spawn" fix `34f8dcf`, the `kanbyte.env` entry's
  `KANBYTE_ENV` name fix `869fd2c`, and the branding in-place spelling
  correction `28df5e3` — the glossary describes the CURRENT brand, and a new
  "Brand name" entry preserves the rename history).
  Flow diagrams pinned/untouched. Landed deltas are NOT rewritten — the only
  exception pattern is a mechanical owner-approved name precision fix (the
  proposal's rename-note pattern).
- **Parity discipline**: no routes/scopes/events without a parity-matrix +
  AGENT_API + `parity_matrix_coverage.rs` update; kanbyte contains NO LLM logic
  (orchestration only); portability (env-driven, no new config keys); secrets
  env-only.
- **Escalation rule**: a test/build never patches the app under test — app gaps
  are STOP-and-report, they become separate changes.
- **Destructive acts require confirmation** (owner doctrine, binding repo-wide —
  landed with `1c72178`: settings spec requirement + GLOSSARY "Destructive action
  confirmation"). Every destructive act without in-app undo MUST present a dialog
  stating what is destroyed, that there is no undo, and a cancel opportunity
  (dismiss = no call, no event; the DeleteControl contract). Canonical instance:
  `resources/js/components/board/DeleteControl.tsx`; the settings-local
  `DestructiveConfirm` gates Restore-default + Clear-override. Audit rows in
  `openspec/changes/refine-settings-ux-and-prompt-variables/design.md` record
  the deferrals (CLI `--force`, agents/destroy, tokens/revoke — confirmation
  required when that UI ships). New changes inherit the policy.
- After ANY `src/` change lands: rebuild (`cargo build`) + redeploy dev :8000
  (restart pattern above) + verify endpoints 200. After any frontend change:
  `npm run build` before Playwright (e2e serves from `public/build`).

## Key documents

- `docs/E2E_FLOW_TEST_PLAN.md` — the e2e suite runbook (three legs, phase walk,
  §11 divergences ALL RESOLVED, §7 live-leg + owner acceptance).
- `docs/LIVE_SMOKE_RUNBOOK.md` — the owner-triggered smoke (TODO #1; file-tier
  semantics since `d15332a`).
- `docs/AGENT_API.md` — the API surface + event vocabulary (§3.7 settings is
  file-tier).
- `docs/DEPLOYMENT.md` — the container + in-project deployment guide (container
  section file-tier since `d11d89e`; the `KANBYTE_ENV`-on-volume persistence
  answer).
- `kanbyte/kanbyte.env.example` — the settings-file format + every key (committed).
- `GLOSSARY.md` — terminology source of truth (add-only).
- `openspec/changes/<name>/` — every change's proposal/design/tasks/specs (all
  remain OPEN per stacking; `tasks.md` carries the reviewer notes).
- `openspec/diagrams/Flow.drawio` — the pinned flow (XML source of truth).