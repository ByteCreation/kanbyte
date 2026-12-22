//! B8 adapter-swap test (task 2.8; gap G3): proves the `Herdr` domain trait is
//! substitutable — the same adapter-agnostic lifecycle code runs unchanged
//! against the no-op stub and a recording adapter, via `&mut dyn Herdr`.
//!
//! The stub stands in until the real herdr adapter lands (gap G3); when it
//! does, the real adapter implements `app::domain::herdr::Herdr` in
//! `src/infra/herdr` and drops into the same lifecycle code without changes.

use app::domain::herdr::{Herdr, HerdrTabId, HerdrWorkspaceId};

/// No-op stub adapter: keeps the app runnable without herdr (design decision 7).
struct NoopHerdr;

impl Herdr for NoopHerdr {
    fn ensure_workspace(&mut self, _ticket_ref: &str) -> HerdrWorkspaceId {
        HerdrWorkspaceId::new(0)
    }

    fn open_tab_in_workspace(
        &mut self,
        _workspace: HerdrWorkspaceId,
        _session_name: &str,
        _session_id: &str,
    ) -> HerdrTabId {
        HerdrTabId::new(0)
    }

    fn close_tab(&mut self, _tab: HerdrTabId) {}

    fn close_workspace(&mut self, _ticket_ref: &str) {}

    fn archive_session(&mut self, _session_name: &str) {}
}

/// Recording adapter used to prove the lifecycle actually drives the port.
#[derive(Default)]
struct RecordingHerdr {
    opened: Vec<(String, String)>,
    opened_in: Vec<HerdrWorkspaceId>,
    ensured: Vec<String>,
    closed: Vec<HerdrTabId>,
    closed_workspaces: Vec<String>,
    archived: Vec<String>,
    workspaces: Vec<(String, HerdrWorkspaceId)>,
    next_tab_id: u64,
    next_workspace_id: u64,
}

impl RecordingHerdr {
    fn new() -> Self {
        Self {
            opened: Vec::new(),
            opened_in: Vec::new(),
            ensured: Vec::new(),
            closed: Vec::new(),
            closed_workspaces: Vec::new(),
            archived: Vec::new(),
            workspaces: Vec::new(),
            next_tab_id: 1,
            next_workspace_id: 1,
        }
    }
}

impl Herdr for RecordingHerdr {
    fn ensure_workspace(&mut self, ticket_ref: &str) -> HerdrWorkspaceId {
        self.ensured.push(ticket_ref.to_string());
        // One workspace per reference: a repeat ensure reuses the handle
        // (idempotency, add-herdr-ticket-workspaces D1).
        if let Some((_, workspace)) = self.workspaces.iter().find(|(seen, _)| seen == ticket_ref) {
            return *workspace;
        }
        let workspace = HerdrWorkspaceId::new(self.next_workspace_id);
        self.next_workspace_id += 1;
        self.workspaces.push((ticket_ref.to_string(), workspace));
        workspace
    }

    fn open_tab_in_workspace(
        &mut self,
        workspace: HerdrWorkspaceId,
        session_name: &str,
        session_id: &str,
    ) -> HerdrTabId {
        self.opened_in.push(workspace);
        self.opened.push((session_name.to_string(), session_id.to_string()));
        let tab = HerdrTabId::new(self.next_tab_id);
        self.next_tab_id += 1;
        tab
    }

    fn close_tab(&mut self, tab: HerdrTabId) {
        self.closed.push(tab);
    }

    fn close_workspace(&mut self, ticket_ref: &str) {
        self.closed_workspaces.push(ticket_ref.to_string());
    }

    fn archive_session(&mut self, session_name: &str) {
        self.archived.push(session_name.to_string());
    }
}

/// Adapter-agnostic stage lifecycle: ensure the ticket's workspace, open a
/// tab per session inside it, then on stage advance archive each session and
/// close its tab (agent-integration R2/R4; add-herdr-ticket-workspaces D1).
fn run_stage_session_lifecycle(herdr: &mut dyn Herdr, ticket_ref: &str, sessions: &[(&str, &str)]) -> Vec<HerdrTabId> {
    let workspace = herdr.ensure_workspace(ticket_ref);
    let tabs: Vec<HerdrTabId> = sessions
        .iter()
        .map(|(session, session_id)| herdr.open_tab_in_workspace(workspace, session, session_id))
        .collect();
    for ((session, _session_id), tab) in sessions.iter().zip(&tabs) {
        herdr.archive_session(session);
        herdr.close_tab(*tab);
    }
    tabs
}

#[test]
fn stub_and_recording_adapters_are_interchangeable() {
    let sessions = [
        ("KB-1 Brief KANBYTE", "ses_1"),
        ("KB-1 Tasks TASK-EXECUTOR", "ses_2"),
        ("KB-1 Tasks TASK-EXECUTOR-REVIEWER", "ses_3"),
    ];

    let mut stub = NoopHerdr;
    let stub_tabs = run_stage_session_lifecycle(&mut stub, "KB-1", &sessions);
    assert_eq!(stub_tabs.len(), sessions.len());

    let mut recorder = RecordingHerdr::new();
    let recorder_tabs = run_stage_session_lifecycle(&mut recorder, "KB-1", &sessions);

    assert_eq!(recorder_tabs.len(), sessions.len());
    let opened: Vec<(&str, &str)> = recorder
        .opened
        .iter()
        .map(|(name, id)| (name.as_str(), id.as_str()))
        .collect();
    assert_eq!(opened, sessions);
    assert_eq!(
        recorder.ensured,
        ["KB-1".to_string()],
        "the ticket's workspace is ensured once for the whole stage"
    );
    assert!(
        recorder
            .opened_in
            .iter()
            .all(|workspace| *workspace == recorder.opened_in[0]),
        "every tab lands in the SAME ticket workspace"
    );
    assert_eq!(
        recorder.archived,
        [
            "KB-1 Brief KANBYTE",
            "KB-1 Tasks TASK-EXECUTOR",
            "KB-1 Tasks TASK-EXECUTOR-REVIEWER"
        ]
    );
    assert_eq!(recorder.closed.len(), sessions.len());
}

#[test]
fn adapters_swap_behind_the_same_trait_object() {
    fn lifecycle_with(herdr: &mut dyn Herdr) -> usize {
        run_stage_session_lifecycle(herdr, "KB-1", &[("KB-1 Brief KANBYTE", "ses_1")]).len()
    }

    let mut stub = NoopHerdr;
    let mut recorder = RecordingHerdr::new();

    assert_eq!(lifecycle_with(&mut stub), 1);
    assert_eq!(lifecycle_with(&mut recorder), 1);
    assert_eq!(
        recorder.opened,
        [("KB-1 Brief KANBYTE".to_string(), "ses_1".to_string())]
    );
}
