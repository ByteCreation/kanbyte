//! herdr tab lifecycle port (design decision 7): the external herdr tool is
//! isolated behind this swappable trait so the core stays testable and the app
//! remains runnable without herdr via a no-op stub. The real adapter is
//! deferred (gap G3) and will implement this trait in `src/infra/herdr`.
//!
//! Ticket workspaces (add-herdr-ticket-workspaces): the ticket reference is
//! the herdr WORKSPACE grouping every session the ticket spawns —
//! [`Herdr::ensure_workspace`] resolves-or-creates the ticket's workspace by
//! label, and [`Herdr::open_tab_in_workspace`] places each tab inside it.
//!
//! Workspace closure (align-agent-lifecycle D3.3): [`Herdr::close_workspace`]
//! closes the chain's workspaces at chain close — AFTER the chain's tabs are
//! gone. This supersedes the never-close reading, scoped to Done: every
//! non-Done ticket's workspace stays open as the organization surface.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HerdrTabId(u64);

impl HerdrTabId {
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    pub fn as_u64(&self) -> u64 {
        self.0
    }
}

/// The ticket's herdr workspace handle — mirrors [`HerdrTabId`]: an opaque
/// `u64` the adapter maps to herdr's workspace id string (`wN`). KanByte
/// stores NO workspace ids (herdr holds the truth; resolution survives
/// restarts via the ticket reference's label).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HerdrWorkspaceId(u64);

impl HerdrWorkspaceId {
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    pub fn as_u64(&self) -> u64 {
        self.0
    }
}

/// The answer to "does this ticket's session have a live herdr tab?" —
/// TRI-state, because "can't tell" (herdr unreachable) is a different state
/// from "the tab is gone" (herdr reachable, no tab for the session):
///
/// - [`TabLiveness::Live`] — herdr is reachable and a tab for the session
///   exists in the ticket's workspace.
/// - [`TabLiveness::Gone`] — herdr is reachable but NO tab for the session
///   exists (the tab was closed, or the workspace is absent) — the stale-
///   handle case a reconnect must repair.
/// - [`TabLiveness::Unknown`] — herdr is unreachable or the query failed:
///   the adapter cannot tell. Callers fall back to their recorded state
///   (the conservative choice) rather than assume the tab is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TabLiveness {
    Live,
    Gone,
    Unknown,
}

pub trait Herdr {
    /// Resolve-or-create the herdr workspace labeled with `ticket_ref` —
    /// idempotent per ticket (one workspace per reference, stable handle).
    /// The real adapter caches per instance, then resolves by label via
    /// `workspace list` (herdr holds the truth — a fresh instance re-resolves
    /// with NO kanbyte-side state), creating on a miss. KanByte never closes
    /// a workspace while the ticket lives (design D4; superseded at chain
    /// close by align-agent-lifecycle D3.3 — see [`Herdr::close_workspace`]).
    fn ensure_workspace(&mut self, ticket_ref: &str) -> HerdrWorkspaceId;

    /// Open a herdr tab for `session_name` bound to the OpenCode session
    /// `session_id` INSIDE `workspace`; returns the tab handle. The real
    /// adapter gives the tab's pane a process — it starts the session's agent
    /// in the pane (`herdr agent start ... -- --session <session_id>`) — so a
    /// tab is never a bare shell the user must attach by hand. Sub-agent tabs
    /// are added to the herdr session just after the owning agent's tab
    /// (agent-integration R2), all inside the ticket's workspace.
    fn open_tab_in_workspace(
        &mut self,
        workspace: HerdrWorkspaceId,
        session_name: &str,
        session_id: &str,
    ) -> HerdrTabId;

    /// Close a tab, e.g. previous-stage sub-agents on stage advance
    /// (agent-integration R4). Tabs only — a workspace closes at chain close
    /// through [`Herdr::close_workspace`], never here.
    fn close_tab(&mut self, tab: HerdrTabId);

    /// Close the ticket's herdr workspace — the chain-close cleanup
    /// (align-agent-lifecycle D3.3). The workspace is identified by its
    /// ticket-reference LABEL (the [`Herdr::ensure_workspace`] contract): the
    /// real adapter resolves it from the instance cache or a `workspace list`
    /// label match (herdr holds the truth — a fresh chain-close instance
    /// knows nothing of the spawn-time handles), then runs
    /// `herdr workspace close <id>`. A lookup miss (no such workspace —
    /// already closed, or never created) warns and no-ops; a failed close is
    /// warned, never propagated (the port is infallible).
    ///
    /// Idempotency note (align-agent-lifecycle tasks 4.1/4.2): a retried chain
    /// close may call this for a reference whose workspace is already gone —
    /// the label lookup finds nothing, the call warns and no-ops, and the
    /// Done transition stands. Callers needing a hard "only once" guarantee
    /// gate on their own local record (the runs' `Completed` stamp).
    ///
    /// Scope: KanByte closes a workspace ONLY at chain close, AFTER the
    /// chain's tabs are gone (this supersedes add-herdr-ticket-workspaces'
    /// never-close requirement, scoped to Done) — every non-Done ticket's
    /// workspace stays open as the organization surface.
    fn close_workspace(&mut self, ticket_ref: &str);

    /// Archive a session's sub-agents (agent-integration R4).
    fn archive_session(&mut self, session_name: &str);

    /// Probe herdr for a live tab of `session_name` in the workspace labeled
    /// with `ticket_ref` — the [`TabLiveness`] tri-state that lets a reconnect
    /// tell a genuinely live tab (no-op) from a stale recorded handle (the tab
    /// was closed in herdr — restore) from a herdr it cannot query (trust the
    /// recorded handle). The probe is STATELESS (herdr holds the truth via a
    /// label-resolved `tab list`), so a fresh per-request adapter answers it
    /// with no kanbyte-side state.
    ///
    /// The default is [`TabLiveness::Unknown`]: adapters that cannot probe
    /// (test fakes, the degraded stub) keep the caller's recorded-handle
    /// behavior — conservative, and idempotency-preserving. The real adapter
    /// (`crate::infra::herdr::RealHerdr`) overrides it.
    fn tab_liveness(&mut self, _ticket_ref: &str, _session_name: &str) -> TabLiveness {
        TabLiveness::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct RecordingHerdr {
        open_tabs: Vec<HerdrTabId>,
        opened_sessions: Vec<(String, String)>,
        opened_workspaces: Vec<HerdrWorkspaceId>,
        ensured_refs: Vec<String>,
        workspaces: HashMap<String, HerdrWorkspaceId>,
        closed_tabs: Vec<HerdrTabId>,
        closed_workspaces: Vec<String>,
        archived_sessions: Vec<String>,
        next_tab_id: u64,
        next_workspace_id: u64,
    }

    impl RecordingHerdr {
        fn new() -> Self {
            Self {
                open_tabs: Vec::new(),
                opened_sessions: Vec::new(),
                opened_workspaces: Vec::new(),
                ensured_refs: Vec::new(),
                workspaces: HashMap::new(),
                closed_tabs: Vec::new(),
                closed_workspaces: Vec::new(),
                archived_sessions: Vec::new(),
                next_tab_id: 1,
                next_workspace_id: 1,
            }
        }
    }

    impl Herdr for RecordingHerdr {
        fn ensure_workspace(&mut self, ticket_ref: &str) -> HerdrWorkspaceId {
            self.ensured_refs.push(ticket_ref.to_string());
            if let Some(workspace) = self.workspaces.get(ticket_ref) {
                return *workspace;
            }
            let workspace = HerdrWorkspaceId::new(self.next_workspace_id);
            self.next_workspace_id += 1;
            self.workspaces.insert(ticket_ref.to_string(), workspace);
            workspace
        }

        fn open_tab_in_workspace(
            &mut self,
            workspace: HerdrWorkspaceId,
            session_name: &str,
            session_id: &str,
        ) -> HerdrTabId {
            self.opened_workspaces.push(workspace);
            self.opened_sessions
                .push((session_name.to_string(), session_id.to_string()));
            let tab = HerdrTabId::new(self.next_tab_id);
            self.next_tab_id += 1;
            self.open_tabs.push(tab);
            tab
        }

        fn close_tab(&mut self, tab: HerdrTabId) {
            self.open_tabs.retain(|open| *open != tab);
            self.closed_tabs.push(tab);
        }

        fn close_workspace(&mut self, ticket_ref: &str) {
            // The workspace is gone once closed — a retried close finds
            // nothing (the adapter's idempotency, mirrored by the fake).
            self.workspaces.remove(ticket_ref);
            self.closed_workspaces.push(ticket_ref.to_string());
        }

        fn archive_session(&mut self, session_name: &str) {
            self.archived_sessions.push(session_name.to_string());
        }
    }

    #[test]
    fn ensure_workspace_is_idempotent_per_ticket_reference() {
        let mut herdr = RecordingHerdr::new();

        let first = herdr.ensure_workspace("KB-7");
        let second = herdr.ensure_workspace("KB-7");

        assert_eq!(first, second, "the same reference, the same stable handle");
        assert_eq!(herdr.ensured_refs, ["KB-7", "KB-7"], "both calls recorded");
        assert_eq!(
            herdr.workspaces.len(),
            1,
            "one workspace per ticket reference — the second ensure reuses it"
        );
    }

    #[test]
    fn distinct_tickets_get_distinct_workspaces() {
        let mut herdr = RecordingHerdr::new();

        let kb7 = herdr.ensure_workspace("KB-7");
        let kb9 = herdr.ensure_workspace("KB-9");

        assert_ne!(kb7, kb9, "each ticket reference groups its own sessions");
        assert_eq!(herdr.workspaces.len(), 2);
    }

    #[test]
    fn open_tab_in_workspace_records_the_workspace_and_session_identity() {
        let mut herdr = RecordingHerdr::new();
        let workspace = herdr.ensure_workspace("KB-7");

        herdr.open_tab_in_workspace(workspace, "KB-7 Tasks TASK-BUILDER", "ses_7b");

        assert_eq!(
            herdr.opened_workspaces,
            [workspace],
            "the tab carries the ticket's workspace handle"
        );
        assert_eq!(
            herdr.opened_sessions,
            [("KB-7 Tasks TASK-BUILDER".to_string(), "ses_7b".to_string())],
            "the tab carries the OpenCode session it must attach to"
        );
    }

    #[test]
    fn open_tab_returns_unique_handles() {
        let mut herdr = RecordingHerdr::new();
        let workspace = herdr.ensure_workspace("KB-1");

        let first = herdr.open_tab_in_workspace(workspace, "KB-1 Brief KANBYTE", "ses_own");
        let second = herdr.open_tab_in_workspace(workspace, "KB-1 Spec SPEC-WRITER", "ses_sub");

        assert_ne!(first, second);
        assert_eq!(first.as_u64(), 1);
        assert_eq!(second.as_u64(), 2);
    }

    #[test]
    fn close_tab_records_the_closure() {
        let mut herdr = RecordingHerdr::new();
        let workspace = herdr.ensure_workspace("KB-1");
        let tab = herdr.open_tab_in_workspace(workspace, "KB-1 Tasks TASK-EXECUTOR", "ses_exec");

        herdr.close_tab(tab);

        assert_eq!(herdr.closed_tabs, [tab]);
        assert!(!herdr.open_tabs.contains(&tab));
    }

    #[test]
    fn close_workspace_records_the_closure() {
        // align-agent-lifecycle D3.3 — the chain-close cleanup leg: the
        // workspace closes by its ticket-reference label, and once closed it
        // is gone (a retried chain close finds nothing — idempotent).
        let mut herdr = RecordingHerdr::new();
        let workspace = herdr.ensure_workspace("KB-7");
        herdr.open_tab_in_workspace(workspace, "KB-7 Brief KANBYTE", "ses_own");

        herdr.close_workspace("KB-7");

        assert_eq!(herdr.closed_workspaces, ["KB-7"]);
        assert!(
            !herdr.workspaces.contains_key("KB-7"),
            "the closed workspace leaves the registry"
        );
    }

    #[test]
    fn archive_session_records_the_session() {
        let mut herdr = RecordingHerdr::new();

        herdr.archive_session("KB-1 Spec SPEC-WRITER");
        herdr.archive_session("KB-1 Spec SPEC-REVIEWER");

        assert_eq!(
            herdr.archived_sessions,
            ["KB-1 Spec SPEC-WRITER", "KB-1 Spec SPEC-REVIEWER"]
        );
    }

    #[test]
    fn the_trait_is_object_safe_for_adapter_swap() {
        fn lifecycle(herdr: &mut dyn Herdr) -> HerdrTabId {
            let workspace = herdr.ensure_workspace("KB-1");
            let tab = herdr.open_tab_in_workspace(workspace, "KB-1 Brief KANBYTE", "ses_own");
            // The chain-close leg rides the same trait object (align-agent-
            // lifecycle D3.3): object safety covers close_workspace too.
            herdr.close_workspace("KB-1");
            tab
        }

        let mut herdr = RecordingHerdr::new();
        let tab = lifecycle(&mut herdr);

        assert_eq!(
            herdr.opened_sessions,
            [("KB-1 Brief KANBYTE".to_string(), "ses_own".to_string())]
        );
        assert_eq!(herdr.closed_workspaces, ["KB-1"]);
        assert_eq!(tab.as_u64(), 1);
    }
}
