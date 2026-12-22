//! B8 adapter-swap test (task 2.8; gap G3): proves the `Herdr` domain trait is
//! substitutable — the same adapter-agnostic lifecycle code runs unchanged
//! against the no-op stub and a recording adapter, via `&mut dyn Herdr`.
//!
//! The stub stands in until the real herdr adapter lands (gap G3); when it
//! does, the real adapter implements `app::domain::herdr::Herdr` in
//! `src/infra/herdr` and drops into the same lifecycle code without changes.

use app::domain::herdr::{Herdr, HerdrTabId};

/// No-op stub adapter: keeps the app runnable without herdr (design decision 7).
struct NoopHerdr;

impl Herdr for NoopHerdr {
    fn open_tab(&mut self, _session_name: &str, _session_id: &str) -> HerdrTabId {
        HerdrTabId::new(0)
    }

    fn close_tab(&mut self, _tab: HerdrTabId) {}

    fn archive_session(&mut self, _session_name: &str) {}
}

/// Recording adapter used to prove the lifecycle actually drives the port.
#[derive(Default)]
struct RecordingHerdr {
    opened: Vec<(String, String)>,
    closed: Vec<HerdrTabId>,
    archived: Vec<String>,
    next_tab_id: u64,
}

impl RecordingHerdr {
    fn new() -> Self {
        Self {
            opened: Vec::new(),
            closed: Vec::new(),
            archived: Vec::new(),
            next_tab_id: 1,
        }
    }
}

impl Herdr for RecordingHerdr {
    fn open_tab(&mut self, session_name: &str, session_id: &str) -> HerdrTabId {
        self.opened.push((session_name.to_string(), session_id.to_string()));
        let tab = HerdrTabId::new(self.next_tab_id);
        self.next_tab_id += 1;
        tab
    }

    fn close_tab(&mut self, tab: HerdrTabId) {
        self.closed.push(tab);
    }

    fn archive_session(&mut self, session_name: &str) {
        self.archived.push(session_name.to_string());
    }
}

/// Adapter-agnostic stage lifecycle: open a tab per session, then on stage
/// advance archive each session and close its tab (agent-integration R2/R4).
fn run_stage_session_lifecycle(herdr: &mut dyn Herdr, sessions: &[(&str, &str)]) -> Vec<HerdrTabId> {
    let tabs: Vec<HerdrTabId> = sessions
        .iter()
        .map(|(session, session_id)| herdr.open_tab(session, session_id))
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
        ("KB-1 KanByte agent", "ses_1"),
        ("KB-1 TASK-EXECUTOR ada", "ses_2"),
        ("KB-1 TASK-EXECUTOR-REVIEWER bo", "ses_3"),
    ];

    let mut stub = NoopHerdr;
    let stub_tabs = run_stage_session_lifecycle(&mut stub, &sessions);
    assert_eq!(stub_tabs.len(), sessions.len());

    let mut recorder = RecordingHerdr::new();
    let recorder_tabs = run_stage_session_lifecycle(&mut recorder, &sessions);

    assert_eq!(recorder_tabs.len(), sessions.len());
    let opened: Vec<(&str, &str)> = recorder
        .opened
        .iter()
        .map(|(name, id)| (name.as_str(), id.as_str()))
        .collect();
    assert_eq!(opened, sessions);
    assert_eq!(
        recorder.archived,
        [
            "KB-1 KanByte agent",
            "KB-1 TASK-EXECUTOR ada",
            "KB-1 TASK-EXECUTOR-REVIEWER bo"
        ]
    );
    assert_eq!(recorder.closed.len(), sessions.len());
}

#[test]
fn adapters_swap_behind_the_same_trait_object() {
    fn lifecycle_with(herdr: &mut dyn Herdr) -> usize {
        run_stage_session_lifecycle(herdr, &[("KB-1 KanByte agent", "ses_1")]).len()
    }

    let mut stub = NoopHerdr;
    let mut recorder = RecordingHerdr::new();

    assert_eq!(lifecycle_with(&mut stub), 1);
    assert_eq!(lifecycle_with(&mut recorder), 1);
    assert_eq!(
        recorder.opened,
        [("KB-1 KanByte agent".to_string(), "ses_1".to_string())]
    );
}
