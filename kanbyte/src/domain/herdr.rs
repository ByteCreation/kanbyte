//! herdr tab lifecycle port (design decision 7): the external herdr tool is
//! isolated behind this swappable trait so the core stays testable and the app
//! remains runnable without herdr via a no-op stub. The real adapter is
//! deferred (gap G3) and will implement this trait in `src/infra/herdr`.
//!
//! Ticket workspaces (add-herdr-ticket-workspaces): the ticket reference is
//! the herdr WORKSPACE grouping every session the ticket spawns —
//! [`Herdr::ensure_workspace`] resolves-or-creates the ticket's workspace by
//! label, and [`Herdr::open_tab_in_workspace`] places each tab inside it.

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

pub trait Herdr {
    /// Resolve-or-create the herdr workspace labeled with `ticket_ref` —
    /// idempotent per ticket (one workspace per reference, stable handle).
    /// The real adapter caches per instance, then resolves by label via
    /// `workspace list` (herdr holds the truth — a fresh instance re-resolves
    /// with NO kanbyte-side state), creating on a miss. KanByte NEVER closes
    /// a workspace (design D4): closure is the user's manual herdr operation,
    /// at Done or otherwise.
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
    /// (agent-integration R4). Tabs only — never a workspace (design D4).
    fn close_tab(&mut self, tab: HerdrTabId);

    /// Archive a session's sub-agents (agent-integration R4).
    fn archive_session(&mut self, session_name: &str);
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

        herdr.open_tab_in_workspace(workspace, "KB-7 TASK-BUILDER demo run (seeded)", "ses_7b");

        assert_eq!(
            herdr.opened_workspaces,
            [workspace],
            "the tab carries the ticket's workspace handle"
        );
        assert_eq!(
            herdr.opened_sessions,
            [("KB-7 TASK-BUILDER demo run (seeded)".to_string(), "ses_7b".to_string())],
            "the tab carries the OpenCode session it must attach to"
        );
    }

    #[test]
    fn open_tab_returns_unique_handles() {
        let mut herdr = RecordingHerdr::new();
        let workspace = herdr.ensure_workspace("KB-1");

        let first = herdr.open_tab_in_workspace(workspace, "KB-1 KanByte agent", "ses_own");
        let second = herdr.open_tab_in_workspace(workspace, "KB-1 SPEC-WRITER ada", "ses_sub");

        assert_ne!(first, second);
        assert_eq!(first.as_u64(), 1);
        assert_eq!(second.as_u64(), 2);
    }

    #[test]
    fn close_tab_records_the_closure() {
        let mut herdr = RecordingHerdr::new();
        let workspace = herdr.ensure_workspace("KB-1");
        let tab = herdr.open_tab_in_workspace(workspace, "KB-1 TASK-EXECUTOR ada", "ses_exec");

        herdr.close_tab(tab);

        assert_eq!(herdr.closed_tabs, [tab]);
        assert!(!herdr.open_tabs.contains(&tab));
    }

    #[test]
    fn archive_session_records_the_session() {
        let mut herdr = RecordingHerdr::new();

        herdr.archive_session("KB-1 SPEC-WRITER ada");
        herdr.archive_session("KB-1 SPEC-REVIEWER bo");

        assert_eq!(
            herdr.archived_sessions,
            ["KB-1 SPEC-WRITER ada", "KB-1 SPEC-REVIEWER bo"]
        );
    }

    #[test]
    fn the_trait_is_object_safe_for_adapter_swap() {
        fn lifecycle(herdr: &mut dyn Herdr) -> HerdrTabId {
            let workspace = herdr.ensure_workspace("KB-1");
            herdr.open_tab_in_workspace(workspace, "KB-1 KanByte agent", "ses_own")
        }

        let mut herdr = RecordingHerdr::new();
        let tab = lifecycle(&mut herdr);

        assert_eq!(
            herdr.opened_sessions,
            [("KB-1 KanByte agent".to_string(), "ses_own".to_string())]
        );
        assert_eq!(tab.as_u64(), 1);
    }
}
