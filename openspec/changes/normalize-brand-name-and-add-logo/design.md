# Design — normalize-brand-name-and-add-logo

## Grounding (read-verified against the current tree, HEAD 2641fab; the design-system §9 round landed c38460b)

- **UI-facing "KanByte" in resources/js**: Board.tsx:109 (Head "KanByte Board"),
  :118 (h1 "KanByte") — post-§9 one-line drift from the original :110/:119
  (reviewer footnote 2; the strings are intact); Settings.tsx:832 (dialog "KanByte offers no undo"),
  :1338 (Head "KanByte Settings"), :1347 (h1 "KanByte"); Setup.tsx:175 (Head
  "KanByte Setup"), :179 (h1 "Welcome to KanByte"), :381 ("KanByte API");
  TicketCard.tsx:276 (heading "Review prompt — to the owning KanByte agent").
  Plus code comments: Settings.tsx:63/:1343, TicketCard.tsx:34/:269.
- **app.html head**: NO icon `<link>` at all (only the fonts preconnect +
  stylesheet) — the browser falls back to `/favicon.ico`, which exists
  (`public/favicon.ico`, 15086 bytes, "MS Windows icon resource - 3 icons,
  48x48, 32x32" — a generic placeholder, NOT a brand mark). So "have the website
  icon use the icon" = introduce the Kb mark as the real site icon.
- **openspec main specs**: 20 "KanByte" mentions across 6 specs — ALL
  product-name PROSE, ZERO literal display-string pins (verified line-by-line:
  "the owning KanByte agent", "KanByte SHALL maintain", "the KanByte brand
  title", etc.). So no spec-vs-spec contradiction arises from a global casing
  requirement.
- **env vars** (exclusions): KANBYTE_AGENT, KANBYTE_API_BASE, KANBYTE_ENV,
  KANBYTE_HIGH_THINKING, KANBYTE_LIVE_SPAWN, KANBYTE_SEED_TOKEN,
  KANBYTE_SHIM_QUIET.
- **ticket refs** (exclusion): KB-1 … KB-42 (the KB- prefix).
- **session title**: agent.rs:156-157 `owning_session_name` →
  `format!("{reference} KANBYTE")` yields "KB-7 KANBYTE" (doc comments :152-153/
  :488; pins assert "KB-7 KANBYTE" at :490 + :590). The "KB-7 Brief KANBYTE"
  strings in opencode.rs:201-242 are MOCK FIXTURES (arbitrary session names in
  driver tests, 7 occurrences — NOT the domain function).
- **src string literals (definitive sweep)**: a full `"[^"]*KanByte[^"]*"` sweep
  of src/ (minus false positives where the enum variant `Actor::KanByteAgent`
  sits between two quotes, e.g. event_log.rs:344/345) finds the literals
  classified in D2-R1. NOTE: the reviewer's "exactly three (complete set)" and
  the coordinator's independent addendum sweep CONVERGED on the same five
  additional mid-string literals — the set below is the verified complete list.

## D1 — Capability: a NEW `branding` capability (ADDED-only)

**RECOMMENDATION: a new `branding` capability with 3 ADDED requirements** (brand
name + short form; brand logo; website icon). Rationale: branding is a new
cross-cutting concern (casing + logo + icon) that applies everywhere; a new
ADDED-only capability is the known-clean pattern (no stacking). The alternative
(MODIFIEDs on board-ui/settings for the header brand) is **NOT needed**: no spec
requirement pins a literal "KanByte" display string, so there is nothing to
MODIFY — the branding capability's global casing requirement governs the display
strings, and the spec prose mentions are updated by the mechanical rename.

## D2 — Rename surface + exclusions (full consistency)

**RECOMMENDATION: FULL mechanical consistency.** The rename touches:
- UI display strings (resources/js — the ~10 listed above + the e2e pins).
- Code comments (resources/js, src/*.rs).
- Tests (pipeline_engine 12, contract 12, artifact_service 5, api_tickets 5,
  opencode.rs session-title pins).
- e2e pins (settings.spec.ts 8 display-string pins — MUST follow or the suite
  breaks).
- Docs (GLOSSARY 19, AGENT_API.md 6, DEPLOYMENT.md, parity-matrix.md,
  click-through-checklist.md).
- openspec spec brand mentions (20 prose — updated for consistency, NOT via
  MODIFIED deltas; see D1).

**EXCLUSIONS (ALWAYS stay — identifiers/conventions, NOT display brand):**
- Environment variables: `KANBYTE_ENV`, `KANBYTE_SEED_TOKEN`,
  `KANBYTE_LIVE_SPAWN`, `KANBYTE_HIGH_THINKING`, `KANBYTE_API_BASE`,
  `KANBYTE_AGENT`, `KANBYTE_SHIM_QUIET` (src/config/services.rs +
  middleware/console comments).
- The ticket-reference prefix "KB-" (owner ruling: ticket refs stay "KB-12";
  no stored-data, probe, pin, or title-reference churn).
- The event-actor wire identifier (R1a below — parity-documented, parsed,
  stored; the history-dropdown actor label is a wire value rendered as-is).

### D2-R1 — Rust production string literals (SPEC-REVIEWER correction + coordinator addendum)

The reviewer's verdict flagged that D2 omitted the user-facing Rust string
literals; the reviewer's "exactly three (complete set)" was then found
INCOMPLETE by the coordinator's independent sweep (which converged with the
spec-writer's own literal sweep). The reviewer OWNED the correction (their
earlier sweep was head-40-truncated, hiding the five) — the converged sweep
is the verified complete set. Classified:

**R1a — EXCLUDE (wire identifier, NOT display brand):** `event_log.rs:28`
`Actor::KanByteAgent => "KanByte agent"`. This is the event ACTOR CHANNEL:
documented in `parity-matrix.md:27-28`, PARSED at `scoped_token_auth.rs:62` +
`sqlite/events.rs:45`, ASSERTED in contract tests + `event_log.rs:442`, and
STORED in historical events. Renaming it = a wire-behavior change (flips the
E-gate to IN — a parity-matrix.md update), breaks the contract tests, and
creates stored-data inconsistency (old events "KanByte agent" vs new "Kanbyte
agent"). It is an EXPLICIT exclusion, not a silent omission. Its parsers
(`scoped_token_auth.rs:62`, `sqlite/events.rs:45`) + the `event_log.rs:442`
test pin stay with it. (If the owner later wants "Kanbyte agent" there, that is
a SEPARATE wire-behavior change with parity + migration implications — out of
scope here.) The history-dropdown actor label is a wire value rendered as-is.

**R1b — RENAME (server-generated display label):** `settings.rs:257`
`Self::KanbyteApiBase => "KanByte API base"` → "Kanbyte API base". Its purpose
is display (`key.label()` → the API `"label"` field at settings.rs:44 → the UI
`setting.label` at Settings.tsx:242); not stored, not parsed; the wire SHAPE is
unchanged (the `label` field stays a string). The builder verifies whether any
parity/e2e test asserts the exact value (test churn, covered by D2's "tests").

**R1c — RENAME (user-facing CLI text):** `console/setup.rs:29/141/148`
("KanByte setup", "KanByte API", "KanByte setup complete") → "Kanbyte".
Presentation, safe (no wire/data implications). NOTE: the real path is
`src/console/setup.rs` (not `interface/cli/`).

**Extension — five additional mid-string literals (coordinator addendum;
writer's sweep converged — ALL RENAME):**
1. `agent_supervisor.rs:70` — `nudge_prompt()`: "KanByte supervisor: this run
   on ticket {} has stopped sending heartbeats…" — SESSION-FACING prompt
   delivered to the stalled run's owning-agent session (user-visible in the
   OpenCode transcript). No test/e2e pins. RENAME (same class as D3's
   session-facing logic; prompt content, not stored/parsed wire).
2. `live_spawn.rs:939` — spawn prompt header: "You are the owning KanByte
   agent for ticket {ticket_ref}. KanByte API: {api_base}" — SESSION-FACING
   prompt to the spawned owning agent (live_spawn is gate-OFF by default, but
   user-visible when ON). RENAME (session-facing prose).
3. `live_spawn.rs:944` — `tracing::warn!`: "KANBYTE_SEED_TOKEN is unset — the
   spawned agent cannot authenticate with the KanByte API" — LOG message. RENAME
   the brand portion ("KanByte API" → "Kanbyte API"); the env-var NAME inside
   (`KANBYTE_SEED_TOKEN`) STAYS (identifier exclusion). Zero wire risk.
4. `agent_integration.rs:417` — `tracing::warn!`: "OpenCode sub-agent session
   archive failed — the KanByte-side archival stands: {error}" — LOG message
   (fail-soft archive path). RENAME (log prose; D2 already covers src COMMENTS —
   developer-facing prose — so log messages are the same class).
5. `tickets.rs:148` — event content: `format!("review prompt to the owning
   KanByte agent: {message}")` recorded as the `message_injected` EVENT body —
   STORED event prose, rendered in the history dropdown. PINNED by
   `tests/api_tickets.rs:273` + `e2e/controls.spec.ts:186` (exact-string
   assertions); DESCRIBED in `parity-matrix.md:53` (parenthetical). RENAME — it
   is DISPLAY prose, not a parsed channel identifier (R1a's distinction: R1a is
   PARSED + stored as a channel value; this is free-text event content).
   Renaming gives new events the new brand; OLD stored events keep the old text
   (prose-only inconsistency, same as any copy change — no parse/migration
   implication). Test churn (2 pins) + the parity-matrix parenthetical follow
   under D2's "tests"/docs surface. **CONFIRMED BY SPEC-REVIEWER (unconditional
   green light, 2026-12-27):** FREE-TEXT event content (display prose), NOT a
   parsed channel — the R1a distinction holds; the parity-matrix.md:53
   parenthetical is a DOC SYNC (event kind, channel, wire shape unchanged —
   E-gate stays OUT); the stored-data touch is PROSE-ONLY.

**E-gate: OUT holds** — with R1a's event-actor EXCLUSION (the parity-documented
wire identifier stays) + the session title being an internal value. Had R1a
renamed the actor, the E-gate would flip to IN (parity-matrix.md:27-28); the
exclusion keeps it OUT.

**Rationale for full consistency**: leaving specs/GLOSSARY saying "KanByte" while
the UI says "Kanbyte" is exactly the kind of spec-vs-surface contradiction the
SPEC-REVIEWER catches (the D4b lesson). The rename is mechanical + the gates
catch breakage.

## D3 — Session title: FOLLOW (ADJUDICATED)

The lifetime owning session is named `{ref} KANBYTE` via
`agent.rs:156-157` `format!("{reference} KANBYTE")` — which yields
**"KB-7 KANBYTE"** (NOT "KB-7 Brief KANBYTE"; the "Brief" was conflated with
sub-agent naming — the reviewer's accuracy note, confirmed in tree). The
"KB-7 Brief KANBYTE" strings in `opencode.rs:201-242` are MOCK FIXTURES
(arbitrary session names in driver tests, 7 occurrences — not the domain
function). User-visible in the OpenCode session list.

**RULING (reviewer): FOLLOW** — `format!("{reference} KANBYTE")` →
`{ref} Kanbyte` (user-visible in the OpenCode session list; the owner's casing
ask applies to it). The code comment calls "KANBYTE" "the KANBYTE role"
(all-caps, mirroring the sub-agent `<ROLE-IN-CAPS>` convention) — FOLLOW is a
deliberate brand-consistency choice; the owner can override if he prefers the
all-caps role token.
- The stray probe keys on the KB- REFERENCE prefix ("KB-*"), so title-brand
  casing does NOT affect probes.
- The domain pins (`agent.rs:490` + `:590` assert "KB-7 KANBYTE"; plus a THIRD
  fixture pin at `agent.rs:687` — a herdr session-list entry in the test
  module, recorded per the reviewer's footnote 1) + doc comments
  (:152-153/:488) + the GLOSSARY `{ref} KANBYTE` mention follow.
- The `opencode.rs` mock fixtures may stay OR follow for consistency (builder's
  call — they are arbitrary session names, not the domain function); the
  builder implements per the FUNCTION (`agent.rs:157` + its pins).
- **Completeness note (post-landing fold, 2026-12-27):** the FOLLOW ruling
  covers the session-title FORMAT (`{ref} Kanbyte`) — every downstream
  pin/consumer of `owning_session_name`'s output follows (~40+ sites in
  tests/e2e/mocks/docs/prompts; the all-caps KANBYTE token was missed by this
  design's case-sensitive "KanByte" grounding sweep). The :490/:590/:687 +
  GLOSSARY enumeration is the domain function's OWN pins — illustrative, not
  exhaustive; the gates forced completeness and all followed (builder
  completion report, flagged-not-absorbed). No package contradiction: the
  ruling is the title format, not a fixed site list.

## D4 — Logo: vector "Kb" monogram

> **SUPERSEDED (2026-12-29) by D8** — the owner rejected the hand-authored
> geometric monogram as "childish"; the signed-off redesign (Inter outlined
> wordmark + Kb mini + #2563eb accent bar) is D8. D4's text is PRESERVED for
> history; its "geometric monogram" constraints are RETIRED.

Owner ruling: a clean geometric VECTOR monogram ("Kb" mark) in the brand palette,
NOT AI-generated raster. Constraints:
- Geometric "Kb" monogram (K-cap + b-lower).
- Brand palette: primary blue + zinc (the design-system tokens); theme-aware
  (light/dark variants or currentColor-driven).
- Crisp at 16px (favicon legibility is the HARD constraint); simple enough to
  read at icon sizes.
- Authored as SVG by the builder (the geometry is the builder's — design.md
  specifies constraints, not the exact paths).
- Asset location: `public/favicon.svg` (+ PNG fallback + apple-touch-icon as
  cheap).

**Scope: NO header brand mark** (the owner asked for a logo + website icon, NOT
a header mark — do not add one unprompted). A reusable Logo component
(`components/ui/`) is NOT warranted for now (favicon-only scope); revisit if the
owner wants a header mark.

## D5 — Website icon (favicon) integration

The app head (`resources/views/app.html`) emits explicit icon `<link>` tags:
- SVG primary: `<link rel="icon" type="image/svg+xml" href="/favicon.svg">`.
- PNG fallback (older browsers): `<link rel="icon" type="image/png" sizes="…">`.
- apple-touch-icon (iOS): `<link rel="apple-touch-icon" href="…">`.

The existing `public/favicon.ico` (generic placeholder): REPLACE with the Kb
mark at ico sizes (16/32/48), OR keep as a legacy fallback. **RECOMMENDATION:**
with explicit `<link>` tags, modern browsers use the SVG/PNG (favicon.ico becomes
the fallback only); replacing it with the Kb mark (if tooling allows) makes the
default fallback brand-consistent too. **Builder decides + RECORDS the decision.**

Verification: the served head emits the icon links (e2e pin if cheap).

(Post-correction D8: the integration surface is UNCHANGED — same four files +
same head `<link>` tags; the "Kb mark" they carry is now the D8 MINI mark. The
e2e head-link pins board.spec.ts:26-32 survive — they pin the tags/hrefs, not the
mark's design.)

## D6 — GLOSSARY: in-place correction + rename entry (ADJUDICATED)

**RULING (reviewer): CONFIRMED** — new entries (add-only): the short form "Kb" +
the logo/monogram. The EXISTING brand entries ("KanByte agent" L9, "KanByte
modes" L237, + 17 mentions): **in-place correction** (spelling corrections — the
referent is unchanged; the glossary describes the CURRENT brand) **+ a NEW
"Brand name" entry recording the rename** (date + old spelling + the "Kb" short
form). The rename entry preserves the history (the add-only SPIRIT); the brand
entries are spelling corrections, not history deletions. This is a reasonable,
recorded balance.

## D7 — HCI grounding (consistent with the design system)

Branding is grounded in the same heuristics as the design system:
- **H4 consistency & standards**: ONE brand casing everywhere (UI + docs + specs).
- **H6 recognition**: the Kb monogram + a consistent brand make the product
  recognizable.
- **H8 aesthetic & minimalist design**: a clean geometric monogram (not decorative
  noise).

## D8 — Logo redesign correction round (owner sign-off 2026-12-29)

**VEHICLE — DECISION: fold as a CORRECTION ROUND into THIS change** (NOT a new
eighth change). SPEC-REVIEWER adjudicates confirmation. Justification:
- **SINGLE SOURCE OF TRUTH**: this change's unpromoted `branding` delta is the
  ONLY spec source pinning the logo (the "Brand logo" + "Website icon" ADDED
  requirements). The redesign corrects that source IN PLACE — no duplication, no
  cross-change stacking, no contradiction between two unpromoted changes both
  specifying the logo.
- **STAYS ADDED-ONLY**: the correction edits this change's OWN ADDED requirements
  in place (they are not yet in main). Operative facts: NO MODIFIED-against-main,
  NO new change directory (the active-change count stays at seven), and
  `openspec validate --all --strict` stays green (17 items). The branding delta
  remains ADDED-only within its own unpromoted change. (The older "archive stays
  empty" framing is stale — promotion pass `7649642` already archived the
  21-change stack, per HANDOFF — but it is irrelevant here: this round adds no
  MODIFIED delta and no new directory.)
- **PRECEDENT**: the D3 completeness fold (commit 4f71143) folded a post-landing
  correction into THIS change — the established correction-round pattern. The
  coordinator's brief offers the fold as the first option.
- **PROMOTION ORDER UNCHANGED**: branding stays SIXTH; the signed-off logo rides
  along (when branding promotes, the approved logo spec lands). A new eighth
  change would add a promotion slot + a stacking dependency on branding (and
  would still have to edit this delta or duplicate/contradict it).
- **EXCLUSIONS CARRY OVER**: the "Brand name and short form" requirement (R1a
  wire value, KB- prefix, KANBYTE_* env) is UNCHANGED — the correction inherits
  it; a new change would have to restate the carry-over exclusions.

Counter-consideration (recorded honestly): the branding implementation landed
(28df5e3) + was admitted; the correction round re-opens tasks.md with new asset
tasks. That is what a correction round IS — the change is unpromoted, so its spec
is still LIVE (the deltas have not landed in main). The D3-fold precedent
confirms post-landing spec corrections to this change are the accepted pattern.

**D4 SUPERSESSION**: the D4 monogram design (geometric hand-authored "Kb",
primary blue + zinc, static two-colour) is SUPERSEDED by the signed-off redesign
below. D4's text is PRESERVED (design.md records history); its "geometric
monogram" constraints are retired.

**THE SIGNED-OFF DESIGN** (owner, 2026-12-29, after iteration — the current
hand-authored monogram is REJECTED as "childish"; the logo must read
professional / stylish / trustworthy):
- **Typeface: INTER** (the bytecreation.co.uk face), shipped as **OUTLINED vector
  paths** — font-independent; the logo SHALL NOT depend on a runtime webfont.
  (NOTE: the app head loads Instrument Sans/Serif from fonts.bunny.net — the logo
  must NOT use those or ANY webfont; the Inter glyphs are outlined + baked into
  SVG paths.)
- **FULL logo = wordmark ONLY**: "Kanbyte" with "Kan" at weight **700** + "byte"
  at weight **300** (strong/light split), SINGLE ink colour. NO monogram, NO
  accent bar in the full logo.
- **MINI logo (favicon mark) = "Kb" monogram**: "K" at weight **700** (bold) +
  "b" at weight **300** (de-bolded/light), PLUS **ONE accent underline bar** in
  brand blue **#2563eb**. The LIGHT version is "the light logo" (the ONLY light
  version); a DARK counterpart (off-white ink #E8E6E1, same blue bar) exists for
  theme.
- **Ink**: light mode charcoal **#191C1F**; dark mode off-white **#E8E6E1**.
  Accent bar **#2563eb** in both.
- **Theme-aware** (light + dark); **crisp at favicon sizes 16/32/48**.
- **Reference language**: bytecreation.co.uk (restrained mark + one sparing
  accent + clean typography).

**DELIVERABLE SURFACE** (replaces the current hand-authored monogram assets):
- `public/favicon.svg` (Kb mini mark), `favicon.ico` (16/32/48),
  `favicon-32x32.png`, `apple-touch-icon.png`. The head `<link>` tags
  (resources/views/app.html) KEEP pointing at these (unchanged hrefs — the e2e
  pins board.spec.ts:26-32 survive).
- The full wordmark is a new surface ONLY if/where a header/brand mark is used;
  the CURRENT landed scope is **favicon-only** (no header mark) — do NOT add a
  header mark unprompted.

**DECIDE (builder + reviewer) — the dark-version mechanism**: the surface is the
four files + the head links "keep pointing at these"; the owner wants theme-aware
(light + dark) with a dark counterpart. Candidate mechanisms: (a) favicon.svg
with an embedded `prefers-color-scheme` media query (SVG `<style>` supports it);
(b) a separate dark asset + a `<link media="(prefers-color-scheme: dark)">` tag
("keep pointing at these" could admit an added dark tag); (c) PNG/ico light-only
+ the SVG carries the theme. **CONSTRAINT (not mechanism)**: theme-aware; the
light version is the only light version; dark = off-white ink #E8E6E1 + same
#2563eb bar; crisp at 16/32/48 in both. The builder records the decision (like
D5's favicon.ico replace-or-keep); the reviewer adjudicates if the mechanism is
constrained.

**SPEC-REVIEWER note (N3, 2026-12-29)**: the favicon is a SEPARATE document —
it CANNOT see the app's in-app theme toggle (the `.dark` class on `<html>` does
not propagate to it). Candidates (a)/(b)/(c) all deliver theme-awareness via the
OS/browser `prefers-color-scheme` — the favicon's dark variant activates on OS
dark mode, NOT on the app's Settings toggle. A 4th option (d) — swap the
`<link>` href on theme change via JS — exists but is heavier and likely beyond
intent. The OS-prefers-color-scheme reading is the standard, sufficient one;
the builder records which the owner intends at implementation so the expectation
is set.

**DECIDED (builder, 2026-12-29) — dark-version mechanism: candidate (a)**: an
embedded `@media (prefers-color-scheme: dark)` query inside
`public/favicon.svg` (its `<style>` block flips `.ink` #191C1F → #E8E6E1; the
accent bar stays #2563eb in both). Rationale: honours "the head links keep
pointing at these" with ZERO added `<link>` tags (app.html untouched — the
board.spec.ts:26-32 pins survive); no JS href-swap (option (d), out of intent
per N3); the raster fallbacks (`favicon.ico` 16/32/48, `favicon-32x32.png`,
`apple-touch-icon.png` 180 on the zinc-50 tile) bake the LIGHT ink — they are
the legacy surfaces for contexts that cannot evaluate the media query, and
light is the app's default theme reading. Crispness at 16/32/48 verified by
native per-size rasterization of the OUTLINED Inter paths (no webfont resolved
at render time — the SVG is font-independent).

**EXCLUSIONS (carry over — must NOT change)**: the event-actor wire value
"KanByte agent" (event_log.rs:28; parsed scoped_token_auth.rs:62 +
sqlite/events.rs:45); the "KB-" ticket-reference prefix; the `KANBYTE_*` env
identifiers. Brand name "Kanbyte"; short form "Kb" = brand abbreviation only.
The correction is **asset-only (public/) + GLOSSARY + openspec — ZERO src/**
(E-gate OUT; no endpoint/wire/scope/event change; cargo NOT required).

**GLOSSARY (builder task — add-only)**: the "Brand logo" entry (:9) pins the
former design → a SUPERSESSION NOTE records the redesign (the hand-authored
geometric monogram is rejected/superseded; the new = Inter outlined wordmark +
Kb mini + #2563eb accent bar; ink #191C1F/#E8E6E1; theme-aware; favicon-only
surface kept). The "Brand name" (:8) + "Website icon" (:10) entries remain
accurate (the short form Kb + the favicon surface are unchanged) — no supersession
needed there (builder verifies).

**HCI grounding (D7 carries over)**: **H8 aesthetic & minimalist design** (the
bytecreation reference: restrained mark + one sparing accent + clean typography —
the redesign refines the mark within the same H8 frame); **H6 recognition** (a
professional/trustworthy mark); **H4 consistency** (the #2563eb accent = the
brand blue / design-system primary token). D7's "geometric monogram" phrasing is
superseded by the Inter-based wordmark + mini; the H8 principle (restrained,
clean, not decorative noise) HOLDS.

**Spec deltas (authored by the spec-writer in this correction round)**: the
"Brand logo" requirement is REWRITTEN in place (the logo system: Inter outlined
wordmark + Kb mini + accent bar + ink/theme/crisp constraints + favicon-only
surface); the "Website icon uses the logo" requirement gets a mini-mark precision
update (the favicon uses the MINI mark; the surface/links are unchanged); the
"Brand name and short form" requirement is UNCHANGED. All remain ADDED requirements
of the unpromoted `branding` capability (no MODIFIED-against-main).

## Resolved decisions (reviewer verdict 2026-12-27: GREEN LIGHT subject to R1)

1. **D1 = a NEW `branding` capability** — CONFIRMED (ADDED-only; no MODIFIED
   deltas; the 20 spec mentions are prose, zero literal display pins).
2. **D2 = FULL-consistency rename** — CONFIRMED IN INTENT; the enumeration is
   completed with D2-R1 (R1a EXCLUDE / R1b + R1c RENAME + the five extension
   literals, all RENAME; tickets.rs:148 flagged for quick reviewer confirmation).
3. **D3 = session title: FOLLOW** — ADJUDICATED (`{ref} KANBYTE` → `{ref}
   Kanbyte`; the function yields "KB-7 KANBYTE"; opencode.rs strings are mocks).
4. **D4 = vector Kb monogram, favicon-only scope** — CONFIRMED (no header mark).
5. **D5 = explicit `<link>` icon tags** — CONFIRMED; favicon.ico replace-or-keep
   is the builder's recorded decision (the requirement allows either).
6. **D6 = GLOSSARY: new entries + in-place brand-entry correction** —
   ADJUDICATED (+ a NEW "Brand name" entry recording the rename).

## Open items

- **tickets.rs:148 (stored-event prose)** — CONFIRMED BY SPEC-REVIEWER
  (unconditional green light, 2026-12-27): RENAME — FREE-TEXT event content
  (display prose), NOT a parsed channel; the parity-matrix.md:53 parenthetical
  is a DOC SYNC (event kind/channel/wire shape unchanged — E-gate stays OUT);
  the stored-data touch is PROSE-ONLY (old events keep the old detail text).
- **D5 (favicon.ico)** — replace with the Kb mark vs keep as a legacy fallback:
  the builder's recorded decision at landing (not a spec blocker).