# Tasks

## 1. Domain layer (trait-first — decision 13)

- [x] 1.1 `src/domain/herdr.rs`: `HerdrWorkspaceId` type (mirrors `HerdrTabId`); `Herdr` trait gains `ensure_workspace(ticket_ref) -> HerdrWorkspaceId` + a workspace-aware tab open (signature implementation's choice — behavior fixed: workspace created/resolved per ticket reference, tab placed inside it)
- [x] 1.2 Trait tests with the stub: ensure_workspace idempotent per reference (stable handle, one workspace per ticket); distinct tickets → distinct workspaces; workspace-aware open records workspace + session identity; object-safety preserved

## 2. Real adapter (`src/infra/herdr/mod.rs`)

- [x] 2.1 `ensure_workspace`: instance cache → `workspace list` label match (`label == ticket_ref`) → `workspace create --label <ref> --no-focus` (pointer `/result/workspace/workspace_id`) → cache; degradation ladder: list fails → try create; create fails → tab WITHOUT `--workspace` + warn; herdr absent → existing synthetic-handle behavior
- [x] 2.2 Workspace-aware tab open: `tab create --workspace <id> --label <name> --no-focus`; herdr's auto-created root tab left alone
- [x] 2.3 Shim tests: create-on-miss (exact argv), reuse-on-hit (no create call), fresh-instance label lookup (restart survival), create-failure fallback (tab without `--workspace`, spawn not failed), root-tab coexistence

## 3. Wiring (`src/application/agent_integration.rs`)

- [x] 3.1 `accept_ticket`: ensure the ticket's workspace before the owning tab opens; `spawn_roster`: ensure (idempotent) before each sub-agent tab; the Go sequence, gates (`live_spawn`), idempotency, and fail-soft contract unchanged
- [x] 3.2 Feature/integration tests: owning + roster tabs carry the ticket's workspace handle; a second roster spawn (or any later tab-opening path) reuses the same workspace (no second workspace per reference); workspace failure never fails the Go request (fail-soft leg). NOTE: stall recovery opens NO herdr tab today (OpenCode-only — `create_regenerated_run`), so it has no workspace behavior to test; do NOT add tab-opening to recovery as part of this change

## 4. Docs + gates

- [x] 4.1 `GLOSSARY.md` ADD-ONLY: new entry "Ticket workspace" (herdr group labeled with the ticket reference; created on first spawn, reused, never closed by kanbyte); existing "herdr" entry definition untouched
- [x] 4.2 `src/infra/herdr/mod.rs` module header: workspace-grouping note (label resolution, degradation ladder, root-tab note); README mention IF user-facing behavior warrants (herdr-visible grouping)
- [x] 4.3 Confirm NO parity/API delta: parity matrix untouched (no route delta), E-gate coverage test green; flow diagram untouched (no herdr layer — verified); `openspec validate --all --strict` green

## 5. Close-out

- [x] 5.1 Done-checklist: first spawn creates workspace; later spawns reuse; degradation ladder; workspace survives Done; full `cargo test` green (trait + shim + feature); additive commit