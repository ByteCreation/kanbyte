//! herdr tab lifecycle adapter (gap G3 — real adapter; design L8): drives the
//! herdr CLI (`HERDR_BIN`, default `herdr`) behind the domain
//! [`Herdr`](crate::domain::herdr::Herdr) port — `tab create --label <name>
//! --no-focus` + the session-attached agent start / `tab close <tab_id>`;
//! `archive_session` closes every tab whose label matches the session,
//! STATELESSLY via `herdr tab list`.
//!
//! Ticket workspaces (add-herdr-ticket-workspaces): every tab opens inside
//! the ticket's herdr workspace — the group labeled with the ticket reference
//! (D1). [`RealHerdr::ensure_workspace`] resolves it: instance cache →
//! `workspace list` label match (herdr holds the truth — a fresh instance
//! re-resolves with NO kanbyte-side state, so restarts lose nothing) →
//! `workspace create --label <ref> --no-focus` on a miss. Workspace closure
//! (align-agent-lifecycle D3.3 — supersedes the never-close reading, scoped
//! to Done): [`RealHerdr::close_workspace`] runs `herdr workspace close <id>`
//! at chain close ONLY — instance cache first, then the label match (a fresh
//! chain-close instance knows nothing of the spawn-time handles), lookup miss
//! warns and no-ops; every non-Done ticket's workspace stays open. Degradation
//! ladder (fail-soft, decision 7): workspace list fails → try create; create
//! fails → the tab opens WITHOUT `--workspace` (herdr's default workspace) +
//! warn; herdr absent → today's synthetic-handle behavior. A user-renamed
//! workspace breaks the label match → a fresh workspace is created (documented
//! degradation, not an error). Herdr's workspace create auto-adds a root tab
//! (`wN:t1` probe) — kanbyte leaves it alone (herdr's own; kanbyte manages
//! only its session tabs).
//!
//! `open_tab_in_workspace` binds the tab to its OpenCode session (user-
//! reported bug: a spawned tab sat as a bare shell, so clicking it and typing
//! `opencode` opened a BLANK instance instead of the session): after `tab
//! create`, the new pane is resolved (the create reply's `.result.root_pane.pane_id`,
//! else a `pane list` lookup by tab id) and the session's agent is started
//! in it — `agent start <sanitized-name> --kind opencode --pane <pane_id>
//! --timeout 10000 -- --session <session_id>` (the opencode TUI attaches to the existing
//! session). A name-collision failure retries once with a deterministic
//! suffix; any other failure falls back to `pane run <pane_id> opencode
//! --session <session_id>`; a further failure warns and leaves the
//! label-only tab — Go never fails because of herdr.
//!
//! herdr tab ids are strings (`w7:t2`) while [`HerdrTabId`] is a `u64` — the
//! registry maps this instance's handles to ids for `close_tab`; it lives
//! here (stateful `&mut self`), never in the domain. Archival never trusts
//! it: an instance is built fresh per spawn, so the previous request's tabs
//! exist only in herdr — `archive_session` asks `tab list` and closes by
//! label (review finding round 2). Fail-soft throughout (the trait cannot
//! return errors): a missing binary, a down server, a non-zero exit, or an
//! unparseable reply warns and degrades to a synthetic handle / no-op — the
//! app stays runnable without herdr (design decision 7). The stub in
//! `tests/herdr_adapter_swap.rs` stays as the test double.

use std::collections::HashMap;
use std::process::Command;

use serde_json::Value;

use crate::domain::herdr::{Herdr, HerdrTabId, HerdrWorkspaceId, TabLiveness};

/// herdr agent names must match `[a-z][a-z0-9_-]{0,31}` (the installed
/// binary is the authority) — the cap [`sanitize_agent_name`] truncates to.
const AGENT_NAME_MAX: usize = 32;

/// The `--timeout` (ms) passed to `herdr agent start`: how long herdr waits
/// for the agent to reach interactive readiness. herdr's own default is 30000
/// (30s) — exactly the framework's per-request budget — so an agent that is
/// slow to start (load, cold cache) would block the request for its full
/// startup wait, exhaust the budget, and answer `TimedOut`/503 BEFORE the
/// fail-soft ladder runs and before the caller can log its event (the A7 live
/// smoke finding: restart lost its `session_recovered` event and tab binding
/// to a 30s `agent start` hang). Bounding the wait well under the budget lets
/// the ladder degrade to a bare-shell tab in time, so the durable restart
/// (session + run + event) always lands and the response returns 200. An agent
/// that needs longer than this is attached by hand — the fail-soft trade.
const AGENT_START_TIMEOUT_MS: &str = "10000";

/// The real [`Herdr`] adapter: herdr CLI calls + the `u64`↔tab-id registry.
pub struct RealHerdr {
    /// The herdr binary (`HERDR_BIN`, default `herdr` on PATH).
    bin: String,
    /// This instance's open tabs per handle (the herdr id) — `close_tab`'s
    /// lookup. Archival goes through `tab list`, not this registry: tabs
    /// from an earlier request are registered nowhere here yet still close.
    registry: HashMap<u64, String>,
    /// This instance's workspace handles per herdr workspace id (`wN`) —
    /// `open_tab_in_workspace`'s lookup; an unregistered handle is the
    /// degradation sentinel (the tab opens WITHOUT `--workspace`).
    workspace_registry: HashMap<u64, String>,
    /// Instance cache (ticket reference → workspace handle): the first
    /// ensure per instance resolves/creates, later ones ride the cache.
    /// NOT persisted — herdr's label state is the durable truth (D5).
    workspace_cache: HashMap<String, u64>,
    next_id: u64,
    next_workspace_id: u64,
}

/// The outcome of one herdr command. `open_tab` needs the failed command's
/// stderr to pick its fallback ladder (name collision vs anything else),
/// which [`RealHerdr::run`] drops.
struct HerdrReply {
    success: bool,
    stdout: String,
    stderr: String,
}

impl RealHerdr {
    /// Explicit construction (tests, custom wiring): the binary path the
    /// caller resolved through the settings service (add-file-driven-config
    /// D4 — the settings env tier retired; the old `from_config` had no
    /// callers).
    pub fn new(bin: impl Into<String>) -> Self {
        Self {
            bin: bin.into(),
            registry: HashMap::new(),
            workspace_registry: HashMap::new(),
            workspace_cache: HashMap::new(),
            next_id: 1,
            next_workspace_id: 1,
        }
    }

    /// Runs the herdr binary, returning its full reply. Any failure (missing
    /// binary, non-zero exit) warns and yields `success: false` — the port is
    /// infallible, so callers degrade instead of propagating (L8).
    fn run_full(&self, args: &[&str]) -> HerdrReply {
        match Command::new(&self.bin).args(args).output() {
            Ok(output) => {
                let reply = HerdrReply {
                    success: output.status.success(),
                    stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                    stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
                };
                if !reply.success {
                    tracing::warn!(
                        bin = %self.bin,
                        args = ?args,
                        status = %output.status,
                        stderr = %reply.stderr.trim(),
                        "herdr command failed"
                    );
                }
                reply
            }
            Err(error) => {
                tracing::warn!(bin = %self.bin, args = ?args, "herdr command could not run: {error}");
                HerdrReply {
                    success: false,
                    stdout: String::new(),
                    stderr: error.to_string(),
                }
            }
        }
    }

    /// [`Self::run_full`], stdout on a successful exit; `None` on any failure
    /// (already warned).
    fn run(&self, args: &[&str]) -> Option<String> {
        let reply = self.run_full(args);
        reply.success.then_some(reply.stdout)
    }

    /// The new tab's pane: the create reply's root pane (herdr: `tab create`
    /// returns `.result.tab` and `.result.root_pane`), else a `pane list`
    /// lookup by tab id. `None` (no pane anywhere) → the tab cannot be
    /// attached; the caller leaves it label-only.
    fn resolve_pane(&self, create_reply: &Value, tab_id: &str) -> Option<String> {
        if let Some(pane_id) = create_reply
            .pointer("/result/root_pane/pane_id")
            .and_then(Value::as_str)
        {
            return Some(pane_id.to_string());
        }
        let stdout = self.run(&["pane", "list"])?;
        let panes = serde_json::from_str::<Value>(&stdout)
            .ok()?
            .pointer("/result/panes")
            .and_then(Value::as_array)?
            .clone();
        panes
            .iter()
            .find(|pane| pane.get("tab_id").and_then(Value::as_str) == Some(tab_id))
            .and_then(|pane| pane.get("pane_id").and_then(Value::as_str))
            .map(str::to_string)
    }

    /// Binds the tab's pane to the OpenCode session: prefers the recognized
    /// agent (`agent start <name> --kind opencode --pane <pane> --timeout 10000 -- --session
    /// <id>` — the opencode TUI attaches to the existing session), retries
    /// once with a deterministic suffix on a name collision, then falls back
    /// to typing the attach command into the pane (`pane run <pane> opencode
    /// --session <id>`). Every failure warns; the last resort leaves the
    /// label-only tab (fail-soft — Go never fails because of herdr).
    fn attach_agent(&self, session_name: &str, session_id: &str, pane_id: &str) {
        let name = sanitize_agent_name(session_name);

        let reply = self.run_full(&agent_start_args(&name, pane_id, session_id));
        if reply.success {
            return;
        }
        if self.agent_started_but_blocked(&reply.stderr, pane_id, session_id) {
            return;
        }
        if looks_like_name_conflict(&reply.stderr) {
            let retry = self.run_full(&agent_start_args(&dedup_name(&name, session_id), pane_id, session_id));
            if retry.success {
                return;
            }
            if self.agent_started_but_blocked(&retry.stderr, pane_id, session_id) {
                return;
            }
        }

        // Last resort: run the attach command in the pane itself.
        if self
            .run(&["pane", "run", pane_id, "opencode", "--session", session_id])
            .is_none()
        {
            tracing::warn!(
                pane = pane_id,
                session = session_id,
                "herdr agent attach failed on every path — the tab stays a bare shell"
            );
        }
    }

    /// `agent_not_ready` (herdr: the agent started but is blocked at startup):
    /// the pane is occupied by the agent process, so the `pane run` fallback
    /// would type into a running opencode — stop instead, warned.
    fn agent_started_but_blocked(&self, stderr: &str, pane_id: &str, session_id: &str) -> bool {
        if !looks_like_not_ready(stderr) {
            return false;
        }
        tracing::warn!(
            pane = pane_id,
            session = session_id,
            "herdr agent start reported the agent not ready — the pane is occupied; no pane-run fallback"
        );
        true
    }

    /// The herdr workspace id (`wN`) whose entry in `workspace list` carries
    /// `label == ticket_ref` — the label resolution that survives kanbyte
    /// restarts with NO kanbyte-side state (herdr holds the truth, D5).
    /// `None` on a failed/unparseable list or no match: the caller falls
    /// through to create-on-miss (the degradation ladder's first rung).
    fn find_workspace_by_label(&self, ticket_ref: &str) -> Option<String> {
        let stdout = self.run(&["workspace", "list"])?;
        let workspaces = serde_json::from_str::<Value>(&stdout)
            .ok()?
            .pointer("/result/workspaces")
            .and_then(Value::as_array)?
            .clone();
        workspaces
            .iter()
            .find(|workspace| workspace.get("label").and_then(Value::as_str) == Some(ticket_ref))
            .and_then(|workspace| workspace.get("workspace_id").and_then(Value::as_str))
            .map(str::to_string)
    }

    /// Register a herdr workspace id under a fresh handle (the workspace
    /// mirror of the tab registry) and cache it under the ticket reference.
    fn register_workspace(&mut self, ticket_ref: &str, workspace_id: String) -> HerdrWorkspaceId {
        let handle = HerdrWorkspaceId::new(self.next_workspace_id);
        self.next_workspace_id += 1;
        self.workspace_registry.insert(handle.as_u64(), workspace_id);
        self.workspace_cache.insert(ticket_ref.to_string(), handle.as_u64());
        handle
    }
}

/// The `agent start` command line: the recognized opencode agent for the
/// pane, with the session id passed through to the agent process (`--` ends
/// herdr's own options; `--session <id>` is opencode's attach-to-existing
/// session flag). `--timeout` bounds herdr's readiness wait to
/// [`AGENT_START_TIMEOUT_MS`] so a slow-starting agent can't exhaust the
/// request budget ahead of the fail-soft ladder (the A7 finding).
fn agent_start_args<'a>(agent_name: &'a str, pane_id: &'a str, session_id: &'a str) -> [&'a str; 12] {
    [
        "agent",
        "start",
        agent_name,
        "--kind",
        "opencode",
        "--pane",
        pane_id,
        "--timeout",
        AGENT_START_TIMEOUT_MS,
        "--",
        "--session",
        session_id,
    ]
}

/// herdr agent names must match `[a-z][a-z0-9_-]{0,31}` and be unique among
/// live agents. The session name's mapping: lowercase; every character
/// outside `[a-z0-9_-]` becomes `-`; runs of `-` collapse and a leading `-`
/// is dropped; truncate to [`AGENT_NAME_MAX`]; trim a trailing `-`; a leading
/// non-letter (e.g. a name starting with a digit) becomes `a`; an empty
/// result is `"agent"`. `"KB-7 Tasks TASK-EXECUTOR-REVIEWER (seeded)"` →
/// `"kb-7-tasks-task-executor-reviewe"` (truncated at the cap).
fn sanitize_agent_name(session_name: &str) -> String {
    let mut name = String::new();
    for ch in session_name.chars() {
        // Lowercase FIRST, then test — an uppercase letter conforms once
        // lowered; anything else (including non-ASCII) becomes '-'.
        let lower = ch.to_ascii_lowercase();
        let mapped = if lower.is_ascii_lowercase() || lower.is_ascii_digit() || lower == '_' || lower == '-' {
            lower
        } else {
            '-'
        };
        if mapped == '-' && (name.is_empty() || name.ends_with('-')) {
            continue;
        }
        name.push(mapped);
    }
    name.truncate(AGENT_NAME_MAX);
    while name.ends_with('-') {
        name.pop();
    }
    if name.is_empty() {
        return "agent".to_string();
    }
    if !name.as_bytes()[0].is_ascii_lowercase() {
        let mut chars = name.chars();
        chars.next();
        name = format!("a{}", chars.as_str());
    }
    name
}

/// The deterministic short suffix for a colliding agent name: an FNV-1a hash
/// of the OpenCode session id → 4 hex digits. The same session always
/// produces the same suffix (across retries and processes), so a retried
/// spawn reuses the name herdr last accepted.
fn dedup_suffix(session_id: &str) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in session_id.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("-{:04x}", hash & 0xffff)
}

/// The retry name when herdr rejects the sanitized name as a duplicate: the
/// base truncated to leave room for the suffix (the total stays within
/// [`AGENT_NAME_MAX`]).
fn dedup_name(base: &str, session_id: &str) -> String {
    let suffix = dedup_suffix(session_id);
    let keep = AGENT_NAME_MAX.saturating_sub(suffix.len());
    format!("{}{}", &base[..base.len().min(keep)], suffix)
}

/// Does an `agent start` failure look like a name collision? herdr server
/// errors are JSON on stderr (exit status 1), but the collision code is not
/// published, so the match is deliberately broad — the retry happens once
/// and every path is fail-soft, so a false positive only costs one attempt.
fn looks_like_name_conflict(stderr: &str) -> bool {
    let lower = stderr.to_lowercase();
    ["exist", "taken", "conflict", "duplicate", "unique", "in use"]
        .iter()
        .any(|word| lower.contains(word))
}

/// `agent_not_ready` — herdr started the agent but it is blocked at startup
/// (the CLI reports it as a server error; the pane stays occupied).
fn looks_like_not_ready(stderr: &str) -> bool {
    let lower = stderr.to_lowercase();
    lower.contains("not_ready") || lower.contains("not ready")
}

impl Herdr for RealHerdr {
    /// Resolve-or-create the ticket's workspace (add-herdr-ticket-workspaces
    /// D3): instance cache → `workspace list` label match → create-on-miss
    /// (`workspace create --label <ref> --no-focus`, reply pointer
    /// `/result/workspace/workspace_id`). Herdr's create auto-adds a root tab
    /// (`wN:t1`) — kanbyte leaves it alone. Degradation: a failed list falls
    /// through to create; a failed create warns and returns a SYNTHETIC
    /// (unregistered) handle — `open_tab_in_workspace` then opens the tab
    /// WITHOUT `--workspace` (herdr's default workspace); the spawn never
    /// fails. The synthetic handle is NOT cached: a later ensure retries.
    fn ensure_workspace(&mut self, ticket_ref: &str) -> HerdrWorkspaceId {
        if let Some(handle) = self.workspace_cache.get(ticket_ref) {
            return HerdrWorkspaceId::new(*handle);
        }

        // Label resolution first: herdr holds the truth, so a fresh instance
        // (post-restart) re-resolves without any kanbyte-side state.
        if let Some(workspace_id) = self.find_workspace_by_label(ticket_ref) {
            return self.register_workspace(ticket_ref, workspace_id);
        }

        // Miss (or the list failed — the ladder's first rung): create.
        let created = self.run_full(&["workspace", "create", "--label", ticket_ref, "--no-focus"]);
        if created.success {
            if let Some(workspace_id) = serde_json::from_str::<Value>(&created.stdout).ok().and_then(|reply| {
                reply
                    .pointer("/result/workspace/workspace_id")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            }) {
                return self.register_workspace(ticket_ref, workspace_id);
            }
            tracing::warn!(
                ticket = ticket_ref,
                "herdr workspace create reply carried no result.workspace.workspace_id — tabs fall back to the default workspace"
            );
        }

        // Second rung: synthetic handle (unregistered) — the tabs open in
        // herdr's default workspace, warned, and the spawn stands.
        let handle = HerdrWorkspaceId::new(self.next_workspace_id);
        self.next_workspace_id += 1;
        tracing::warn!(
            ticket = ticket_ref,
            handle = handle.as_u64(),
            "herdr workspace unavailable — the ticket's tabs fall back to the default workspace"
        );
        handle
    }

    /// `herdr tab create [--workspace <id>] --label <session_name>
    /// --no-focus`; the reply's `result.tab.tab_id` registers under the next
    /// handle. A REGISTERED workspace handle places the tab inside the
    /// ticket's workspace; a synthetic one (the create-failure rung) opens it
    /// in herdr's default workspace — already warned at ensure time. The
    /// tab's pane is then bound to the OpenCode session
    /// ([`RealHerdr::attach_agent`]) so it never stays a bare shell. A failed
    /// or unparseable create warns and returns a synthetic (unregistered)
    /// handle — a later close of it is the unknown-tab no-op below.
    fn open_tab_in_workspace(
        &mut self,
        workspace: HerdrWorkspaceId,
        session_name: &str,
        session_id: &str,
    ) -> HerdrTabId {
        let handle = HerdrTabId::new(self.next_id);
        self.next_id += 1;

        let created = match self.workspace_registry.get(&workspace.as_u64()) {
            Some(workspace_id) => self.run_full(&[
                "tab",
                "create",
                "--workspace",
                workspace_id,
                "--label",
                session_name,
                "--no-focus",
            ]),
            None => self.run_full(&["tab", "create", "--label", session_name, "--no-focus"]),
        };
        if !created.success {
            return handle; // run_full warned — the synthetic handle stands.
        }
        let reply = serde_json::from_str::<Value>(&created.stdout).ok();
        let tab_id = reply.as_ref().and_then(|reply| {
            reply
                .pointer("/result/tab/tab_id")
                .and_then(Value::as_str)
                .map(str::to_string)
        });
        let Some(tab_id) = tab_id else {
            tracing::warn!(
                handle = handle.as_u64(),
                "herdr tab create reply carried no result.tab.tab_id — synthetic handle"
            );
            return handle;
        };
        self.registry.insert(handle.as_u64(), tab_id.clone());

        match reply.as_ref().and_then(|reply| self.resolve_pane(reply, &tab_id)) {
            Some(pane_id) => self.attach_agent(session_name, session_id, &pane_id),
            None => tracing::warn!(
                tab = %tab_id,
                "herdr tab create carried no pane (root_pane or pane list) — the tab stays a bare shell"
            ),
        }
        handle
    }

    /// Registry lookup → `herdr tab close <tab_id>` → deregister. An unknown
    /// or already-closed handle (archive_previous_stage calls archive_session
    /// AND close_tab on the same tab) warns and no-ops (L8).
    fn close_tab(&mut self, tab: HerdrTabId) {
        let Some(tab_id) = self.registry.remove(&tab.as_u64()) else {
            tracing::warn!(
                tab = tab.as_u64(),
                "herdr tab close skipped — unknown or already closed tab"
            );
            return;
        };
        self.run(&["tab", "close", &tab_id]);
    }

    /// Chain-close cleanup (align-agent-lifecycle D3.3 — supersedes the
    /// never-close reading, scoped to Done): `herdr workspace close <id>`,
    /// the id resolved from the instance cache first (this instance's handle),
    /// else the `workspace list` label match (herdr holds the truth — a fresh
    /// chain-close instance knows nothing of the spawn-time handles). A
    /// lookup miss (no workspace labeled with the reference — already closed,
    /// or never created) warns and no-ops: closing a workspace never creates
    /// one (the ensure ladder's create-on-miss rung has NO counterpart here).
    /// Fail-soft: a failed close is warned by [`RealHerdr::run`], never
    /// propagated (the port is infallible).
    fn close_workspace(&mut self, ticket_ref: &str) {
        // The instance cache: this instance ensured (or registered) the
        // workspace — the cached handle maps to the herdr id.
        let cached = self.workspace_cache.remove(ticket_ref);
        let workspace_id = cached
            .and_then(|handle| self.workspace_registry.remove(&handle))
            // Label resolution: the same lookup ensure_workspace uses, minus
            // create-on-miss — a miss here is the degradation, not an error.
            .or_else(|| self.find_workspace_by_label(ticket_ref));
        let Some(workspace_id) = workspace_id else {
            tracing::warn!(
                ticket = ticket_ref,
                "herdr workspace close skipped — no workspace labeled with the reference (already closed, or never created)"
            );
            return;
        };
        self.run(&["workspace", "close", &workspace_id]);
    }

    /// Close every tab whose label equals the session name (L8: archival is
    /// tab closure for the session's sub-agents) — STATELESSLY: `herdr tab
    /// list` is the source of truth, not this instance's registry, so tabs
    /// opened by an earlier request (a fresh instance per spawn knows
    /// nothing of them) still close. Fail-soft: a failed or unparseable
    /// list warns and no-ops.
    fn archive_session(&mut self, session_name: &str) {
        let Some(stdout) = self.run(&["tab", "list"]) else {
            return; // run() warned — the port is infallible.
        };
        let Some(tabs) = serde_json::from_str::<Value>(&stdout)
            .ok()
            .and_then(|reply| reply.pointer("/result/tabs").and_then(Value::as_array).cloned())
        else {
            tracing::warn!(
                session = session_name,
                "herdr tab list reply carried no result.tabs — archival skipped"
            );
            return;
        };
        for tab in tabs {
            if tab.get("label").and_then(Value::as_str) != Some(session_name) {
                continue;
            }
            match tab.get("tab_id").and_then(Value::as_str) {
                Some(tab_id) => {
                    self.run(&["tab", "close", tab_id]);
                }
                None => tracing::warn!(
                    session = session_name,
                    "herdr tab list entry carried no tab_id — tab skipped"
                ),
            }
        }
    }

    /// Probe for a live tab of `session_name` in the workspace labeled
    /// `ticket_ref` — the tri-state reconnect uses to tell a genuinely live
    /// tab (no-op) from a stale recorded handle (the tab was closed in herdr —
    /// restore) from a herdr it cannot query (trust the handle). STATELESS
    /// (herdr holds the truth via label resolution), so a fresh per-request
    /// adapter answers it with no kanbyte-side state.
    ///
    /// Tri-state discipline: a failed `workspace list` / `tab list` (or an
    /// unparseable reply) is [`TabLiveness::Unknown`] — "can't tell", so the
    /// caller conservatively trusts the recorded handle. Only a reply herdr
    /// actually returned yields [`TabLiveness::Live`] / [`TabLiveness::Gone`]:
    /// the workspace absent, or no tab carrying the label inside it, is `Gone`
    /// (the stale case reconnect restores).
    fn tab_liveness(&mut self, ticket_ref: &str, session_name: &str) -> TabLiveness {
        let Some(ws_stdout) = self.run(&["workspace", "list"]) else {
            return TabLiveness::Unknown; // herdr unreachable — can't tell.
        };
        let Some(workspaces) = serde_json::from_str::<Value>(&ws_stdout)
            .ok()
            .and_then(|reply| reply.pointer("/result/workspaces").and_then(Value::as_array).cloned())
        else {
            return TabLiveness::Unknown; // unparseable reply — can't tell.
        };
        let workspace_id = workspaces
            .iter()
            .find(|ws| ws.get("label").and_then(Value::as_str) == Some(ticket_ref))
            .and_then(|ws| ws.get("workspace_id").and_then(Value::as_str))
            .map(str::to_string);
        let Some(workspace_id) = workspace_id else {
            return TabLiveness::Gone; // no workspace labeled with the reference.
        };
        let Some(tabs_stdout) = self.run(&["tab", "list"]) else {
            return TabLiveness::Unknown; // herdr unreachable — can't tell.
        };
        let Some(tabs) = serde_json::from_str::<Value>(&tabs_stdout)
            .ok()
            .and_then(|reply| reply.pointer("/result/tabs").and_then(Value::as_array).cloned())
        else {
            return TabLiveness::Unknown; // unparseable reply — can't tell.
        };
        let live = tabs.iter().any(|tab| {
            tab.get("workspace_id").and_then(Value::as_str) == Some(workspace_id.as_str())
                && tab.get("label").and_then(Value::as_str) == Some(session_name)
        });
        if live { TabLiveness::Live } else { TabLiveness::Gone }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fake herdr CLI: logs its arguments (space-joined) next to itself
    /// and tracks open tabs in a `tabs` file — `tab create` mints an
    /// incrementing `w7:t<N>` id + `w7:p<N>` pane (recorded with the label /
    /// tab), `tab list` answers the real CLI's `result.tabs` shape from the
    /// file, `pane list` the `result.panes` shape from the `panes` file,
    /// `tab close` drops the tab from it. `workspace list` / `workspace
    /// create` / `workspace close` track the real CLI's `result.workspaces` /
    /// `result.workspace` shapes from the `workspaces` file
    /// (add-herdr-ticket-workspaces; the close leg is align-agent-lifecycle
    /// D3.3); herdr's create auto-adds a root tab (`w<N>:t1`, label `root`) exactly
    /// as the live CLI does — kanbyte leaves it alone. Failure flags:
    /// `workspace_list_fail` / `workspace_create_fail` answer a JSON server
    /// error on stderr with exit 1 (the degradation ladder's rungs).
    /// `agent start` and `pane run`
    /// succeed unless a flag file asks otherwise (`agent_start_conflict` —
    /// consumed by the first attempt, `agent_start_not_ready`,
    /// `agent_start_fail`, `pane_run_fail`; server errors are JSON on stderr
    /// with exit 1, like the real CLI) or the `no_root_pane` flag omits
    /// `root_pane` from the create reply. `KANBYTE_SHIM_QUIET` exits
    /// immediately without logging or touching state — the exec warm-up in
    /// `shim_dir` runs quiet so it stays out of both.
    const SHIM: &str = r#"#!/bin/sh
if [ -n "$KANBYTE_SHIM_QUIET" ]; then
    exit 0
fi
DIR="$(dirname "$0")"
echo "$@" >> "$DIR/calls.log"
if [ "$1" = "tab" ] && [ "$2" = "create" ]; then
    N=$(cat "$DIR/count" 2>/dev/null || echo 0)
    N=$((N + 1))
    echo "$N" > "$DIR/count"
    LABEL=""
    while [ $# -gt 0 ]; do
        if [ "$1" = "--label" ]; then LABEL="$2"; fi
        shift
    done
    echo "w7:t$N|$LABEL" >> "$DIR/tabs"
    echo "w7:p$N|w7:t$N" >> "$DIR/panes"
    if [ -f "$DIR/no_root_pane" ]; then
        echo "{\"result\":{\"tab\":{\"tab_id\":\"w7:t$N\"}}}"
    else
        echo "{\"result\":{\"tab\":{\"tab_id\":\"w7:t$N\"},\"root_pane\":{\"pane_id\":\"w7:p$N\"}}}"
    fi
elif [ "$1" = "pane" ] && [ "$2" = "list" ]; then
    printf '{"result":{"panes":['
    if [ -f "$DIR/panes" ]; then
        FIRST=1
        while IFS='|' read -r PID TID; do
            [ -n "$PID" ] || continue
            if [ "$FIRST" = 1 ]; then FIRST=0; else printf ','; fi
            printf '{"pane_id":"%s","tab_id":"%s"}' "$PID" "$TID"
        done < "$DIR/panes"
    fi
    printf ']}}'
elif [ "$1" = "agent" ] && [ "$2" = "start" ]; then
    if [ -f "$DIR/agent_start_conflict" ]; then
        rm "$DIR/agent_start_conflict"
        echo '{"error":{"code":"agent_name_exists","message":"an agent with that name already exists"}}' >&2
        exit 1
    fi
    if [ -f "$DIR/agent_start_not_ready" ]; then
        echo '{"error":{"code":"agent_not_ready","message":"the agent is not ready"}}' >&2
        exit 1
    fi
    if [ -f "$DIR/agent_start_fail" ]; then
        echo '{"error":{"code":"pane_not_at_prompt","message":"the pane is not at an interactive shell prompt"}}' >&2
        exit 1
    fi
    echo '{"result":{"started":true}}'
elif [ "$1" = "pane" ] && [ "$2" = "run" ]; then
    if [ -f "$DIR/pane_run_fail" ]; then
        echo '{"error":{"code":"pane_gone","message":"the pane no longer exists"}}' >&2
        exit 1
    fi
    echo '{"result":{"queued":true}}'
elif [ "$1" = "tab" ] && [ "$2" = "list" ]; then
    printf '{"result":{"tabs":['
    if [ -f "$DIR/tabs" ]; then
        FIRST=1
        while IFS='|' read -r TID LABEL; do
            [ -n "$TID" ] || continue
            WS=${TID%%:*}
            if [ "$FIRST" = 1 ]; then FIRST=0; else printf ','; fi
            printf '{"tab_id":"%s","label":"%s","workspace_id":"%s"}' "$TID" "$LABEL" "$WS"
        done < "$DIR/tabs"
    fi
    printf ']}}'
elif [ "$1" = "tab" ] && [ "$2" = "close" ]; then
    if [ -f "$DIR/tabs" ]; then
        grep -v "^$3|" "$DIR/tabs" > "$DIR/tabs.tmp" || true
        mv "$DIR/tabs.tmp" "$DIR/tabs"
    fi
    echo '{"result":{"closed":true}}'
elif [ "$1" = "workspace" ] && [ "$2" = "list" ]; then
    if [ -f "$DIR/workspace_list_fail" ]; then
        echo '{"error":{"code":"server_unreachable","message":"the herdr server is not reachable"}}' >&2
        exit 1
    fi
    printf '{"result":{"workspaces":['
    if [ -f "$DIR/workspaces" ]; then
        FIRST=1
        while IFS='|' read -r WID LABEL; do
            [ -n "$WID" ] || continue
            if [ "$FIRST" = 1 ]; then FIRST=0; else printf ','; fi
            printf '{"workspace_id":"%s","label":"%s"}' "$WID" "$LABEL"
        done < "$DIR/workspaces"
    fi
    printf ']}}'
elif [ "$1" = "workspace" ] && [ "$2" = "create" ]; then
    if [ -f "$DIR/workspace_create_fail" ]; then
        echo '{"error":{"code":"server_unreachable","message":"workspace create refused"}}' >&2
        exit 1
    fi
    N=$(cat "$DIR/wcount" 2>/dev/null || echo 0)
    N=$((N + 1))
    echo "$N" > "$DIR/wcount"
    LABEL=""
    while [ $# -gt 0 ]; do
        if [ "$1" = "--label" ]; then LABEL="$2"; fi
        shift
    done
    echo "w$N|$LABEL" >> "$DIR/workspaces"
    # herdr's create auto-adds a root tab (the live probe: `wN:t1`) —
    # kanbyte leaves it alone, so the shim tracks it like any tab.
    echo "w$N:t1|root" >> "$DIR/tabs"
    echo "w$N:p1|w$N:t1" >> "$DIR/panes"
    echo "{\"result\":{\"workspace\":{\"workspace_id\":\"w$N\"}}}"
elif [ "$1" = "workspace" ] && [ "$2" = "close" ]; then
    # align-agent-lifecycle D3.3 — the chain-close leg: the workspace (and
    # nothing else) leaves the registry; herdr's real close takes the tabbed
    # group with it, but the shim only tracks the workspace entry.
    if [ -f "$DIR/workspaces" ]; then
        grep -v "^$3|" "$DIR/workspaces" > "$DIR/workspaces.tmp" || true
        mv "$DIR/workspaces.tmp" "$DIR/workspaces"
    fi
    echo '{"result":{"closed":true}}'
fi
"#;

    /// A per-test temp dir holding the shim; its path doubles as `bin`.
    ///
    /// The warm-up exec matters: on this kernel, exec-ing a file moments
    /// after `fs::write` can transiently fail with `ETXTBSY` ("Text file
    /// busy") — retrying until the shim is provably exec-able keeps the
    /// test body's spawns deterministic (the real `herdr` binary, never
    /// freshly written, is unaffected).
    fn shim_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kanbyte-herdr-test-{}-{}", std::process::id(), name));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("herdr-shim");
        std::fs::write(&script, SHIM).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        let mut last_error = None;
        for _ in 0..200 {
            match std::process::Command::new(&script)
                .env("KANBYTE_SHIM_QUIET", "1")
                .output()
            {
                Ok(_) => return dir,
                Err(error) => {
                    last_error = Some(error);
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            }
        }
        panic!("the herdr shim never became exec-able: {last_error:?}");
    }

    /// The herdr calls the shim recorded, in order.
    fn calls(dir: &std::path::Path) -> Vec<String> {
        std::fs::read_to_string(dir.join("calls.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Open a tab WITHOUT a ticket workspace: a synthetic (unregistered)
    /// workspace handle is the degradation ladder's sentinel, so `tab create`
    /// runs without `--workspace` — the pre-workspace call shape, for tests
    /// that are not about workspace placement.
    fn open_tab(herdr: &mut RealHerdr, session_name: &str, session_id: &str) -> HerdrTabId {
        herdr.open_tab_in_workspace(HerdrWorkspaceId::new(0), session_name, session_id)
    }

    #[test]
    fn open_registers_the_created_tab_and_returns_a_handle() {
        let dir = shim_dir("open");
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        let first = open_tab(&mut herdr, "KB-1 Brief KANBYTE", "ses_own");
        let second = open_tab(&mut herdr, "KB-1 Tasks TASK-BUILDER", "ses_sub");

        assert_eq!(first.as_u64(), 1, "handles start at 1 and increment");
        assert_eq!(second.as_u64(), 2);
        assert_eq!(
            calls(&dir),
            [
                "tab create --label KB-1 Brief KANBYTE --no-focus",
                "agent start kb-1-brief-kanbyte --kind opencode --pane w7:p1 --timeout 10000 -- --session ses_own",
                "tab create --label KB-1 Tasks TASK-BUILDER --no-focus",
                "agent start kb-1-tasks-task-builder --kind opencode --pane w7:p2 --timeout 10000 -- --session ses_sub",
            ]
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn open_tab_resolves_the_pane_via_pane_list_when_create_omits_it() {
        // The create reply's `root_pane` is the fast path; when a herdr
        // version omits it, the `pane list` tab→pane lookup resolves the
        // same pane.
        let dir = shim_dir("pane-list-fallback");
        std::fs::write(dir.join("no_root_pane"), "").unwrap();
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        let tab = open_tab(&mut herdr, "KB-7 Tasks TASK-EXECUTOR-REVIEWER (seeded)", "ses_7b");

        assert_eq!(tab.as_u64(), 1);
        assert_eq!(
            calls(&dir),
            [
                "tab create --label KB-7 Tasks TASK-EXECUTOR-REVIEWER (seeded) --no-focus",
                "pane list",
                "agent start kb-7-tasks-task-executor-reviewe --kind opencode --pane w7:p1 --timeout 10000 -- --session ses_7b",
            ]
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn agent_start_failure_falls_back_to_pane_run() {
        let dir = shim_dir("pane-run-fallback");
        std::fs::write(dir.join("agent_start_fail"), "").unwrap();
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        let tab = open_tab(&mut herdr, "KB-7 Brief KANBYTE", "ses_7");

        assert_eq!(
            calls(&dir),
            [
                "tab create --label KB-7 Brief KANBYTE --no-focus",
                "agent start kb-7-brief-kanbyte --kind opencode --pane w7:p1 --timeout 10000 -- --session ses_7",
                "pane run w7:p1 opencode --session ses_7",
            ],
            "the typed attach command is the fallback"
        );
        // Fail-soft: the tab itself stands — it is registered and closable.
        herdr.close_tab(tab);
        assert!(
            calls(&dir).contains(&"tab close w7:t1".to_string()),
            "the failed attach does not unregister the tab"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn both_agent_paths_failing_still_returns_the_tab() {
        // Fail-soft doctrine: Go never fails because of herdr — when every
        // attach path fails, the label-only tab is still returned.
        let dir = shim_dir("both-fail");
        std::fs::write(dir.join("agent_start_fail"), "").unwrap();
        std::fs::write(dir.join("pane_run_fail"), "").unwrap();
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        let tab = open_tab(&mut herdr, "KB-7 Brief KANBYTE", "ses_7");

        assert_eq!(tab.as_u64(), 1, "the tab handle stands");
        assert_eq!(calls(&dir).len(), 3, "create + agent start + pane run, nothing more");
        herdr.close_tab(tab);
        assert!(calls(&dir).contains(&"tab close w7:t1".to_string()));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn duplicate_agent_name_retries_once_with_a_deterministic_suffix() {
        let dir = shim_dir("dup-name");
        std::fs::write(dir.join("agent_start_conflict"), "").unwrap();
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        open_tab(&mut herdr, "KB-7 Brief KANBYTE", "ses_7");

        let suffix = dedup_suffix("ses_7");
        assert_eq!(
            calls(&dir),
            vec![
                "tab create --label KB-7 Brief KANBYTE --no-focus".to_string(),
                "agent start kb-7-brief-kanbyte --kind opencode --pane w7:p1 --timeout 10000 -- --session ses_7"
                    .to_string(),
                format!(
                    "agent start kb-7-brief-kanbyte{suffix} --kind opencode --pane w7:p1 --timeout 10000 -- --session ses_7"
                ),
            ],
            "the collision retries once with the suffixed name; the retry's success ends the ladder"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn agent_not_ready_stops_without_the_pane_run_fallback() {
        // `agent_not_ready`: herdr started the agent but it is blocked at
        // startup — the pane is occupied, so typing into it would
        // double-start opencode. The ladder stops (warned) instead.
        let dir = shim_dir("not-ready");
        std::fs::write(dir.join("agent_start_not_ready"), "").unwrap();
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        let tab = open_tab(&mut herdr, "KB-7 Brief KANBYTE", "ses_7");

        assert_eq!(tab.as_u64(), 1);
        assert_eq!(
            calls(&dir),
            [
                "tab create --label KB-7 Brief KANBYTE --no-focus",
                "agent start kb-7-brief-kanbyte --kind opencode --pane w7:p1 --timeout 10000 -- --session ses_7",
            ],
            "no pane run — the pane already runs the agent"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn close_closes_the_tab_and_deregisters_it() {
        let dir = shim_dir("close");
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());
        let first = open_tab(&mut herdr, "KB-1 Brief KANBYTE", "ses_own");
        let second = open_tab(&mut herdr, "KB-1 Spec SPEC-WRITER", "ses_spec");
        assert_eq!(second.as_u64(), 2);

        herdr.close_tab(first);

        let logged = calls(&dir);
        assert_eq!(
            logged.last().map(String::as_str),
            Some("tab close w7:t1"),
            "the registry's herdr id drives the close"
        );
        assert_eq!(logged.len(), 5, "two opens (create + agent start each) and the close");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn double_close_is_a_no_op() {
        let dir = shim_dir("double-close");
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());
        let tab = open_tab(&mut herdr, "KB-1 Tasks TASK-BUILDER", "ses_builder");

        herdr.close_tab(tab);
        herdr.close_tab(tab); // archive_previous_stage closes the same tab twice

        let logged = calls(&dir);
        assert_eq!(
            logged.iter().filter(|call| call.starts_with("tab close")).count(),
            1,
            "the second close finds no registry entry — warn + no-op"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn archive_session_closes_matching_labels_only() {
        let dir = shim_dir("archive");
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());
        open_tab(&mut herdr, "KB-1 Tasks TASK-BUILDER", "ses_builder");
        open_tab(&mut herdr, "KB-1 Tasks TASK-REVIEWER", "ses_reviewer");

        herdr.archive_session("KB-1 Tasks TASK-REVIEWER");

        let logged = calls(&dir);
        assert_eq!(
            logged.last().map(String::as_str),
            Some("tab close w7:t2"),
            "only the session's tab closes"
        );
        assert_eq!(
            logged,
            [
                "tab create --label KB-1 Tasks TASK-BUILDER --no-focus",
                "agent start kb-1-tasks-task-builder --kind opencode --pane w7:p1 --timeout 10000 -- --session ses_builder",
                "tab create --label KB-1 Tasks TASK-REVIEWER --no-focus",
                "agent start kb-1-tasks-task-reviewer --kind opencode --pane w7:p2 --timeout 10000 -- --session ses_reviewer",
                "tab list",
                "tab close w7:t2",
            ],
            "archival asks the tab list, then closes by id"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn archive_session_closes_tabs_a_previous_instance_opened() {
        // The cross-request case (review finding round 2): each spawn builds
        // a FRESH RealHerdr, so the next stage's archival knows nothing of
        // the previous instance's registry — `tab list` is the source of
        // truth and must still close the predecessor's tabs (R4).
        let dir = shim_dir("cross-instance");
        let shim = dir.join("herdr-shim").to_string_lossy().into_owned();

        let mut instance_a = RealHerdr::new(shim.clone());
        open_tab(&mut instance_a, "KB-1 Brief KANBYTE", "ses_own");
        open_tab(&mut instance_a, "KB-1 Tasks TASK-BUILDER", "ses_builder");

        // A fresh instance (instance B's registry is empty) archives one of
        // the sessions A opened.
        let mut instance_b = RealHerdr::new(shim);
        instance_b.archive_session("KB-1 Tasks TASK-BUILDER");

        let logged = calls(&dir);
        assert_eq!(
            logged.iter().filter(|call| call.starts_with("tab close")).count(),
            1,
            "exactly one tab closes"
        );
        assert_eq!(
            logged.last().map(String::as_str),
            Some("tab close w7:t2"),
            "the label match closes, not the owner's tab"
        );
        let remaining = std::fs::read_to_string(dir.join("tabs")).unwrap();
        assert!(remaining.contains("KB-1 Brief KANBYTE"), "the owner's tab survives");
        assert!(!remaining.contains("TASK-BUILDER"), "the archived tab is gone");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn herdr_down_warns_and_no_ops() {
        // A missing binary: every call degrades — no panic, no error path.
        let mut herdr = RealHerdr::new("/nonexistent/herdr-shim-kanbyte-test");

        // The workspace leg degrades too: list + create both fail, the
        // synthetic handle stands, and the tab opens in the default workspace.
        let workspace = herdr.ensure_workspace("KB-1");
        let tab = open_tab(&mut herdr, "KB-1 Brief KANBYTE", "ses_own");
        assert_eq!(tab.as_u64(), 1, "a synthetic handle keeps the contract");
        herdr.close_tab(tab);
        herdr.archive_session("KB-1 Brief KANBYTE");
        let _ = workspace;
    }

    #[test]
    fn tab_liveness_reports_live_when_the_session_tab_exists() {
        // The probe reads herdr's state (herdr holds the truth): a workspace
        // labeled with the reference carrying a tab with the session's label
        // is Live — a reconnect on it is an idempotent no-op.
        let dir = shim_dir("liveness-live");
        std::fs::write(dir.join("workspaces"), "w7|KB-1\n").unwrap();
        std::fs::write(dir.join("tabs"), "w7:t1|KB-1 Brief KANBYTE\n").unwrap();
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        assert_eq!(
            herdr.tab_liveness("KB-1", "KB-1 Brief KANBYTE"),
            TabLiveness::Live,
            "the session's tab is in the ticket's workspace"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn tab_liveness_reports_gone_when_the_workspace_has_no_such_tab() {
        // The stale-handle case (the A6 finding): the workspace exists but the
        // session's tab was closed in herdr — Gone, so reconnect restores.
        let dir = shim_dir("liveness-gone-no-tab");
        std::fs::write(dir.join("workspaces"), "w7|KB-1\n").unwrap();
        std::fs::write(dir.join("tabs"), "w7:t1|KB-1 Tasks TASK-BUILDER\n").unwrap();
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        assert_eq!(
            herdr.tab_liveness("KB-1", "KB-1 Brief KANBYTE"),
            TabLiveness::Gone,
            "no tab carries the session's label in the workspace"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn tab_liveness_reports_gone_when_the_workspace_is_absent() {
        // The workspace itself is gone (closed in herdr): no tab can exist in
        // it — Gone; the restore path recreates the workspace AND the tab.
        let dir = shim_dir("liveness-gone-no-workspace");
        std::fs::write(dir.join("tabs"), "w7:t1|KB-1 Brief KANBYTE\n").unwrap();
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        assert_eq!(
            herdr.tab_liveness("KB-1", "KB-1 Brief KANBYTE"),
            TabLiveness::Gone,
            "no workspace labeled with the reference"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn tab_liveness_reports_unknown_when_herdr_is_unreachable() {
        // "Can't tell" is NOT "gone": a failed workspace list leaves the
        // caller trusting the recorded handle (the degraded-herdr idempotency
        // the tri-state preserves). A probe failure never masquerades as gone.
        let dir = shim_dir("liveness-unknown");
        std::fs::write(dir.join("workspace_list_fail"), "").unwrap();
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        assert_eq!(
            herdr.tab_liveness("KB-1", "KB-1 Brief KANBYTE"),
            TabLiveness::Unknown,
            "an unreachable herdr answers unknown, not gone"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ensure_workspace_creates_on_label_miss_with_exact_argv() {
        // The create-on-miss rung: the list finds nothing, the create runs
        // with the exact documented argv, and the reply's workspace id
        // registers under a stable handle.
        let dir = shim_dir("ws-create-on-miss");
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        let first = herdr.ensure_workspace("KB-7");
        assert_eq!(
            calls(&dir),
            ["workspace list", "workspace create --label KB-7 --no-focus",],
            "resolve by label first, create on the miss"
        );

        // Idempotent per ticket: the instance cache answers the second
        // ensure — no new herdr calls, the same stable handle.
        let second = herdr.ensure_workspace("KB-7");
        assert_eq!(first, second);
        assert_eq!(calls(&dir).len(), 2, "the cache hit issues no herdr call");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ensure_workspace_reuses_a_label_match_without_creating() {
        // The reuse-on-hit rung: herdr already holds a workspace labeled with
        // the reference — the list match returns it, NO create call runs, and
        // the tab opens inside it.
        let dir = shim_dir("ws-reuse-on-hit");
        std::fs::write(dir.join("workspaces"), "w9|KB-7\n").unwrap();
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        let workspace = herdr.ensure_workspace("KB-7");
        let tab = herdr.open_tab_in_workspace(workspace, "KB-7 Brief KANBYTE", "ses_own");

        let logged = calls(&dir);
        assert_eq!(
            logged,
            [
                "workspace list",
                "tab create --workspace w9 --label KB-7 Brief KANBYTE --no-focus",
                "agent start kb-7-brief-kanbyte --kind opencode --pane w7:p1 --timeout 10000 -- --session ses_own",
            ],
            "the label match resolves the workspace; the tab lands inside it"
        );
        assert!(!logged.iter().any(|call| call.starts_with("workspace create")));
        // A distinct ticket gets its own workspace (create-on-miss again).
        let other = herdr.ensure_workspace("KB-8");
        assert_ne!(other, workspace);
        assert!(
            calls(&dir).contains(&"workspace create --label KB-8 --no-focus".to_string()),
            "the other ticket creates its own workspace"
        );
        herdr.close_tab(tab);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_fresh_instance_re_resolves_the_workspace_by_label() {
        // Restart survival with NO kanbyte-side state (D5): instance B knows
        // nothing of A's cache — the label lookup finds the workspace herdr
        // already holds, and NO second create runs.
        let dir = shim_dir("ws-fresh-instance");
        let shim = dir.join("herdr-shim").to_string_lossy().into_owned();

        let mut instance_a = RealHerdr::new(shim.clone());
        instance_a.ensure_workspace("KB-7");

        let mut instance_b = RealHerdr::new(shim);
        let workspace = instance_b.ensure_workspace("KB-7");
        instance_b.open_tab_in_workspace(workspace, "KB-7 Tasks TASK-BUILDER", "ses_builder");

        let logged = calls(&dir);
        assert_eq!(
            logged
                .iter()
                .filter(|call| call.starts_with("workspace create"))
                .count(),
            1,
            "exactly one create — the second instance resolves by label"
        );
        assert!(
            logged.contains(&"tab create --workspace w1 --label KB-7 Tasks TASK-BUILDER --no-focus".to_string()),
            "the fresh instance's tab lands in the workspace herdr already holds: {logged:?}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn workspace_create_failure_falls_back_to_the_default_workspace() {
        // The degradation ladder's last rung: list fails → create is tried →
        // create fails → the tab opens WITHOUT `--workspace` (herdr's default
        // workspace) and the SPAWN IS NOT FAILED — the tab handle stands and
        // stays closable like any registered tab.
        let dir = shim_dir("ws-create-failure");
        std::fs::write(dir.join("workspace_list_fail"), "").unwrap();
        std::fs::write(dir.join("workspace_create_fail"), "").unwrap();
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        let workspace = herdr.ensure_workspace("KB-1");
        let tab = herdr.open_tab_in_workspace(workspace, "KB-1 Brief KANBYTE", "ses_own");

        assert_eq!(tab.as_u64(), 1, "the tab handle stands — the spawn did not fail");
        let logged = calls(&dir);
        assert_eq!(
            logged.first().map(String::as_str),
            Some("workspace list"),
            "the list is tried first even when it will fail"
        );
        assert!(
            logged.contains(&"workspace create --label KB-1 --no-focus".to_string()),
            "the ladder's first rung: a failed list falls through to create: {logged:?}"
        );
        assert!(
            logged.contains(&"tab create --label KB-1 Brief KANBYTE --no-focus".to_string()),
            "the fallback tab create carries NO --workspace: {logged:?}"
        );
        // The tab is registered like any other — closable.
        herdr.close_tab(tab);
        assert!(calls(&dir).contains(&"tab close w7:t1".to_string()));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_workspace_create_root_tab_coexists_and_is_never_closed() {
        // Herdr's workspace create auto-adds a root tab (`wN:t1`) — kanbyte
        // leaves it alone (D4 territory: kanbyte closes only ITS session
        // tabs mid-ticket, never herdr's own tab). The workspace itself
        // closes only through the explicit chain-close leg (align-agent-
        // lifecycle D3.3), which this lifecycle test never calls.
        let dir = shim_dir("ws-root-tab");
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        let workspace = herdr.ensure_workspace("KB-1");
        let tab = herdr.open_tab_in_workspace(workspace, "KB-1 Brief KANBYTE", "ses_own");
        assert!(
            std::fs::read_to_string(dir.join("tabs"))
                .unwrap()
                .contains("w1:t1|root"),
            "herdr's root tab exists alongside"
        );

        // KanByte's lifecycle touches only its own tab: close + archive.
        herdr.close_tab(tab);
        herdr.archive_session("KB-1 Brief KANBYTE");

        let remaining = std::fs::read_to_string(dir.join("tabs")).unwrap();
        assert!(remaining.contains("w1:t1|root"), "the root tab survives");
        assert!(!remaining.contains("KB-1 Brief KANBYTE"), "the session tab closed");
        // The workspace stays open — only the chain-close leg closes it.
        assert!(
            !calls(&dir).iter().any(|call| call.starts_with("workspace close")),
            "kanbyte never closes a workspace outside chain close"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn close_workspace_closes_by_the_resolved_id() {
        // The chain-close leg (align-agent-lifecycle D3.3): the instance
        // cache resolves the herdr id and `workspace close <id>` runs with
        // the exact argv; the workspace leaves the registry.
        let dir = shim_dir("ws-close-by-id");
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());
        let workspace = herdr.ensure_workspace("KB-7"); // list + create → w1

        herdr.close_workspace("KB-7");

        let logged = calls(&dir);
        assert_eq!(
            logged.last().map(String::as_str),
            Some("workspace close w1"),
            "the resolved id drives the close"
        );
        assert!(
            !std::fs::read_to_string(dir.join("workspaces"))
                .unwrap()
                .contains("KB-7"),
            "the workspace left herdr's registry"
        );
        let _ = workspace;

        // Idempotent: a second close finds no cache entry and no label match
        // — warned, no second herdr call (a retried chain close skips it).
        herdr.close_workspace("KB-7");
        assert_eq!(
            calls(&dir)
                .iter()
                .filter(|call| call.starts_with("workspace close"))
                .count(),
            1,
            "the second close issues no herdr call"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn close_workspace_resolves_a_fresh_instances_workspace_by_label() {
        // The cross-instance case (the chain close builds a FRESH adapter):
        // instance B's cache is empty — the `workspace list` label match
        // resolves the workspace instance A created, and the close runs.
        let dir = shim_dir("ws-close-fresh");
        let shim = dir.join("herdr-shim").to_string_lossy().into_owned();

        let mut instance_a = RealHerdr::new(shim.clone());
        instance_a.ensure_workspace("KB-7");

        let mut instance_b = RealHerdr::new(shim);
        instance_b.close_workspace("KB-7");

        let logged = calls(&dir);
        assert!(
            logged.contains(&"workspace list".to_string()),
            "the fresh instance resolves by label: {logged:?}"
        );
        assert_eq!(
            logged.last().map(String::as_str),
            Some("workspace close w1"),
            "the label-resolved id drives the close"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn close_workspace_lookup_miss_degrades() {
        // No workspace labeled with the reference (never created, or already
        // closed): the label lookup runs, the miss warns, and NO close call
        // runs — closing a workspace never creates one (the ensure ladder's
        // create-on-miss rung has no counterpart here). Fail-soft: no panic,
        // no error path.
        let dir = shim_dir("ws-close-miss");
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        herdr.close_workspace("KB-99");

        let logged = calls(&dir);
        assert_eq!(
            logged,
            ["workspace list"],
            "the lookup runs; the miss degrades to a warn"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn sanitize_maps_session_names_onto_the_herdr_name_shape() {
        // Uppercase → lowercase.
        assert_eq!(sanitize_agent_name("KB-1 Brief KANBYTE"), "kb-1-brief-kanbyte");
        // Spaces and punctuation → '-', runs collapsed.
        assert_eq!(
            sanitize_agent_name("KB-7 Tasks TASK-EXECUTOR-REVIEWER (seeded)"),
            "kb-7-tasks-task-executor-reviewe",
            "the 32-char cap cuts the mapped name"
        );
        // Leading/trailing separators dropped.
        assert_eq!(sanitize_agent_name("  spaced   title  "), "spaced-title");
        // A leading non-letter becomes a letter (herdr's first-char rule);
        // leading separators are dropped before that rule applies.
        assert_eq!(sanitize_agent_name("7-foo"), "a-foo");
        assert_eq!(sanitize_agent_name("-foo"), "foo");
        // Underscores and digits survive; runs of them do not collapse.
        assert_eq!(sanitize_agent_name("a_b__c123"), "a_b__c123");
        // The cap: exactly 32, never more.
        let long = sanitize_agent_name("KB-9 SUPERLONG-ROLE-NAME antidisestablishmentarianism");
        assert_eq!(long.len(), AGENT_NAME_MAX);
        // Degenerate inputs still yield a conforming name.
        assert_eq!(sanitize_agent_name(""), "agent");
        assert_eq!(sanitize_agent_name("!!!"), "agent");
        assert_eq!(sanitize_agent_name("---"), "agent");

        // Every output conforms to `[a-z][a-z0-9_-]{0,31}`.
        for name in [
            "KB-1 Brief KANBYTE",
            "KB-7 Tasks TASK-EXECUTOR-REVIEWER (seeded)",
            "7-foo",
            "",
            "!!!",
            "KB-9 SUPERLONG-ROLE-NAME antidisestablishmentarianism",
        ] {
            let sanitized = sanitize_agent_name(name);
            assert!(
                !sanitized.is_empty() && sanitized.len() <= AGENT_NAME_MAX,
                "{sanitized:?} (from {name:?}) respects the length bounds"
            );
            let mut chars = sanitized.chars();
            assert!(
                chars.next().is_some_and(|c| c.is_ascii_lowercase()),
                "{sanitized:?} (from {name:?}) starts with a lowercase letter"
            );
            assert!(
                sanitized
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-'),
                "{sanitized:?} (from {name:?}) carries only conforming characters"
            );
        }
    }

    #[test]
    fn dedup_suffix_is_deterministic_and_keeps_the_name_within_the_cap() {
        assert_eq!(
            dedup_suffix("ses_7"),
            dedup_suffix("ses_7"),
            "the same session, the same suffix"
        );
        assert_ne!(dedup_suffix("ses_7"), dedup_suffix("ses_8"));

        let base = sanitize_agent_name("KB-7 Tasks TASK-EXECUTOR-REVIEWER (seeded)");
        let deduped = dedup_name(&base, "ses_7");
        assert_eq!(deduped.len(), AGENT_NAME_MAX, "the suffixed name fills the cap exactly");
        assert!(deduped.ends_with(&dedup_suffix("ses_7")));
        assert!(
            deduped.starts_with("kb-7-tasks-task"),
            "the base's identity survives the truncation: {deduped}"
        );

        // A short base keeps its full length + suffix.
        let short = dedup_name("kb-1", "ses_1");
        assert_eq!(short, format!("kb-1{}", dedup_suffix("ses_1")));
        assert!(short.len() <= AGENT_NAME_MAX);
    }

    #[test]
    fn conflict_detection_reads_herdr_server_errors() {
        // Server errors are JSON on stderr; the match is deliberately broad.
        assert!(looks_like_name_conflict(
            r#"{"error":{"code":"agent_name_exists","message":"an agent with that name already exists"}}"#
        ));
        assert!(looks_like_name_conflict("name taken"));
        assert!(looks_like_name_conflict("duplicate agent"));
        assert!(!looks_like_name_conflict(
            r#"{"error":{"code":"pane_not_at_prompt","message":"the pane is not at a shell prompt"}}"#
        ));

        assert!(looks_like_not_ready(
            r#"{"error":{"code":"agent_not_ready","message":"the agent is not ready"}}"#
        ));
        assert!(looks_like_not_ready("agent not ready yet"));
        assert!(!looks_like_not_ready(
            r#"{"error":{"code":"pane_not_at_prompt","message":"the pane is not at a shell prompt"}}"#
        ));
    }
}
