//! herdr tab lifecycle port (design decision 7): the external herdr tool is
//! isolated behind this swappable trait so the core stays testable and the app
//! remains runnable without herdr via a no-op stub. The real adapter is
//! deferred (gap G3) and will implement this trait in `src/infra/herdr`.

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

pub trait Herdr {
    /// Open a herdr tab for `session_name` bound to the OpenCode session
    /// `session_id`; returns the tab handle. The real adapter gives the
    /// tab's pane a process — it starts the session's agent in the pane
    /// (`herdr agent start ... -- --session <session_id>`) — so a tab is
    /// never a bare shell the user must attach by hand. Sub-agent tabs are
    /// added to the herdr session just after the owning agent's tab
    /// (agent-integration R2).
    fn open_tab(&mut self, session_name: &str, session_id: &str) -> HerdrTabId;

    /// Close a tab, e.g. previous-stage sub-agents on stage advance
    /// (agent-integration R4).
    fn close_tab(&mut self, tab: HerdrTabId);

    /// Archive a session's sub-agents (agent-integration R4).
    fn archive_session(&mut self, session_name: &str);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingHerdr {
        open_tabs: Vec<HerdrTabId>,
        opened_sessions: Vec<(String, String)>,
        closed_tabs: Vec<HerdrTabId>,
        archived_sessions: Vec<String>,
        next_tab_id: u64,
    }

    impl RecordingHerdr {
        fn new() -> Self {
            Self {
                open_tabs: Vec::new(),
                opened_sessions: Vec::new(),
                closed_tabs: Vec::new(),
                archived_sessions: Vec::new(),
                next_tab_id: 1,
            }
        }
    }

    impl Herdr for RecordingHerdr {
        fn open_tab(&mut self, session_name: &str, session_id: &str) -> HerdrTabId {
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
    fn open_tab_returns_unique_handles() {
        let mut herdr = RecordingHerdr::new();

        let first = herdr.open_tab("KB-1 KanByte agent", "ses_own");
        let second = herdr.open_tab("KB-1 SPEC-WRITER ada", "ses_sub");

        assert_ne!(first, second);
        assert_eq!(first.as_u64(), 1);
        assert_eq!(second.as_u64(), 2);
    }

    #[test]
    fn open_tab_records_the_session_identity_it_binds() {
        let mut herdr = RecordingHerdr::new();

        herdr.open_tab("KB-7 TASK-BUILDER demo run (seeded)", "ses_7b");

        assert_eq!(
            herdr.opened_sessions,
            [("KB-7 TASK-BUILDER demo run (seeded)".to_string(), "ses_7b".to_string())],
            "the tab carries the OpenCode session it must attach to"
        );
    }

    #[test]
    fn close_tab_records_the_closure() {
        let mut herdr = RecordingHerdr::new();
        let tab = herdr.open_tab("KB-1 TASK-EXECUTOR ada", "ses_exec");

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
            herdr.open_tab("KB-1 KanByte agent", "ses_own")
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
