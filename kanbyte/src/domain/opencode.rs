//! OpenCode session-driving port (Phase D-part-3a; agent-integration R1–R4).
//!
//! The agent-run session lifecycle is domain knowledge: an owning KanByte agent
//! accepts a ticket by renaming its session (`<REF> <very short title>`), spawns
//! its roster as sub-agent sessions, prompts them, and archives them on stage
//! advance. GLOSSARY "OpenCode" makes OpenCode the agent runtime the app drives,
//! and the [`Herdr`](super::herdr::Herdr) precedent isolates each external tool
//! behind a swappable domain trait — so this port lives here, pure (std +
//! internal domain types only; decision 13): signatures carry opaque string
//! session ids and domain [`ThinkingLevel`](super::agent::ThinkingLevel), never
//! OpenCode/HTTP/serde types. The real adapter implements it in
//! `src/infra/opencode` via reqwest; tests use fakes (the B8 swap pattern).
//!
//! Unlike the sync [`Herdr`](super::herdr::Herdr) port (whose real adapter is
//! deferred — gap G3), this port is async: the OpenCode adapter is required now
//! and driving a remote session is inherently async network I/O. Blocking on it
//! inside a sync trait method would repeat the unsound pattern the
//! [`EventLog`](super::event_log::EventLog) trait documents (sync trait vs async
//! runtime). Methods are written in the desugared `impl Future + Send` form the
//! framework itself uses for its driver traits (e.g. laravel-rust's social
//! drivers), so futures are `Send` and the port stays clippy-clean; the trait is
//! NOT object-safe, adapters are substituted generically (`D: SessionDriver`),
//! which the swap tests exercise.

use std::fmt;
use std::future::Future;

use super::agent::ThinkingLevel;

/// An opaque OpenCode session identifier. The domain never interprets it; the
/// adapter maps it to the server's session id (mirrors [`HerdrTabId`](super::herdr::HerdrTabId)).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SessionId(String);

impl SessionId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why a session-driving call failed. Fail-closed: the application layer never
/// guesses; every failure carries a clear message for the event log / caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionDriverError {
    /// The OpenCode server could not be reached, or answered with a server-side
    /// error (5xx). Retrying may succeed.
    Unreachable(String),
    /// The OpenCode server rejected the request (4xx: bad payload, unknown
    /// session, missing credentials). Retrying as-is will not succeed.
    Rejected(String),
}

impl fmt::Display for SessionDriverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(message) => write!(f, "OpenCode server unreachable: {message}"),
            Self::Rejected(message) => write!(f, "OpenCode server rejected the request: {message}"),
        }
    }
}

impl std::error::Error for SessionDriverError {}

/// Drives OpenCode sessions for agent runs (agent-integration R1–R4):
/// create/rename/prompt/archive a session, check session availability
/// (add-session-recovery D1), and spawn sub-agent sessions for the roster.
/// Every id is an opaque [`SessionId`] string — no OpenCode types leak into
/// the domain (decision 13).
pub trait SessionDriver {
    /// Creates a session titled `title`; returns its opaque id.
    fn create_session(&mut self, title: &str) -> impl Future<Output = Result<SessionId, SessionDriverError>> + Send;

    /// Renames a session (the owning agent's acceptance rename to
    /// `<REF> <very short title>` — agent-integration R1).
    fn rename_session(
        &mut self,
        session: &SessionId,
        title: &str,
    ) -> impl Future<Output = Result<(), SessionDriverError>> + Send;

    /// Sends a prompt to a session.
    fn send_prompt(
        &mut self,
        session: &SessionId,
        prompt: &str,
    ) -> impl Future<Output = Result<(), SessionDriverError>> + Send;

    /// Archives a session (agent-integration R4). Archiving is soft: the
    /// session stays queryable, it is no longer active.
    fn archive_session(&mut self, session: &SessionId) -> impl Future<Output = Result<(), SessionDriverError>> + Send;

    /// Whether the session is still AVAILABLE (exists and is not archived —
    /// the soft-archive state KanByte's own closures produce): the "if it is
    /// still available" check session recovery names (add-session-recovery
    /// D1). Fail-soft by contract: a failing endpoint reads as unavailable
    /// (`false`), never as an error that blocks recovery.
    fn session_available(&mut self, session: &SessionId) -> impl Future<Output = bool> + Send;

    /// Spawns a sub-agent session under `parent` titled `title`, running at the
    /// given thinking level (agent-integration R2 roster spawn). Returns the
    /// sub-agent's opaque id.
    fn spawn_sub_agent(
        &mut self,
        parent: &SessionId,
        title: &str,
        thinking: ThinkingLevel,
    ) -> impl Future<Output = Result<SessionId, SessionDriverError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recording fake: proves the trait contract and stands in for the real
    /// adapter in application tests (the B8 pattern).
    #[derive(Default)]
    struct RecordingDriver {
        created: Vec<String>,
        /// Every session id the fake minted (create + spawn) — the fake's
        /// "exists" set for the availability check.
        created_ids: Vec<String>,
        renamed: Vec<(String, String)>,
        prompted: Vec<(String, String)>,
        archived: Vec<String>,
        spawned: Vec<(String, String, ThinkingLevel)>,
        /// Every availability check, in call order (add-session-recovery D1).
        availability_checked: Vec<String>,
        /// Sessions the fake reports UNAVAILABLE; every other CREATED session
        /// reads available.
        unavailable: Vec<String>,
        next_id: u32,
    }

    impl RecordingDriver {
        fn new() -> Self {
            Self::default()
        }

        /// Marks a session unavailable for the availability check.
        fn mark_unavailable(&mut self, session: &str) {
            self.unavailable.push(session.to_string());
        }
    }

    impl SessionDriver for RecordingDriver {
        async fn create_session(&mut self, title: &str) -> Result<SessionId, SessionDriverError> {
            self.created.push(title.to_string());
            let session = self.next_id();
            self.created_ids.push(session.as_str().to_string());
            Ok(session)
        }

        async fn rename_session(&mut self, session: &SessionId, title: &str) -> Result<(), SessionDriverError> {
            self.renamed.push((session.as_str().to_string(), title.to_string()));
            Ok(())
        }

        async fn send_prompt(&mut self, session: &SessionId, prompt: &str) -> Result<(), SessionDriverError> {
            self.prompted.push((session.as_str().to_string(), prompt.to_string()));
            Ok(())
        }

        async fn archive_session(&mut self, session: &SessionId) -> Result<(), SessionDriverError> {
            self.archived.push(session.as_str().to_string());
            Ok(())
        }

        async fn session_available(&mut self, session: &SessionId) -> bool {
            self.availability_checked.push(session.as_str().to_string());
            self.created_ids.iter().any(|id| id == session.as_str())
                && !self.unavailable.iter().any(|id| id == session.as_str())
        }

        async fn spawn_sub_agent(
            &mut self,
            parent: &SessionId,
            title: &str,
            thinking: ThinkingLevel,
        ) -> Result<SessionId, SessionDriverError> {
            self.spawned
                .push((parent.as_str().to_string(), title.to_string(), thinking));
            let session = self.next_id();
            self.created_ids.push(session.as_str().to_string());
            Ok(session)
        }
    }

    impl RecordingDriver {
        fn next_id(&mut self) -> SessionId {
            self.next_id += 1;
            SessionId::new(format!("ses_{}", self.next_id))
        }
    }

    /// Adapter-agnostic lifecycle: the same code drives any `SessionDriver`.
    async fn roster_lifecycle<D: SessionDriver + ?Sized>(driver: &mut D) -> (SessionId, SessionId) {
        let owner = driver.create_session("KB-7 Brief KANBYTE").await.unwrap();
        let sub = driver
            .spawn_sub_agent(&owner, "KB-7 Spec SPEC-WRITER", ThinkingLevel::Default)
            .await
            .unwrap();
        (owner, sub)
    }

    #[tokio::test]
    async fn create_returns_an_opaque_session_id() {
        let mut driver = RecordingDriver::new();

        let session = driver.create_session("KB-7 Brief KANBYTE").await.unwrap();

        assert_eq!(session.as_str(), "ses_1");
        assert_eq!(driver.created, ["KB-7 Brief KANBYTE"]);
    }

    #[tokio::test]
    async fn rename_prompt_and_archive_drive_the_same_session() {
        let mut driver = RecordingDriver::new();
        let session = driver.create_session("old title").await.unwrap();

        driver.rename_session(&session, "KB-7 Brief KANBYTE").await.unwrap();
        driver.send_prompt(&session, "brief the spec writer").await.unwrap();
        driver.archive_session(&session).await.unwrap();

        assert_eq!(
            driver.renamed,
            [("ses_1".to_string(), "KB-7 Brief KANBYTE".to_string())]
        );
        assert_eq!(
            driver.prompted,
            [("ses_1".to_string(), "brief the spec writer".to_string())]
        );
        assert_eq!(driver.archived, ["ses_1"]);
    }

    #[tokio::test]
    async fn spawn_sub_agent_carries_parent_title_and_thinking() {
        let mut driver = RecordingDriver::new();
        let owner = driver.create_session("KB-7 Brief KANBYTE").await.unwrap();

        let reviewer = driver
            .spawn_sub_agent(&owner, "KB-7 Spec SPEC-REVIEWER", ThinkingLevel::High)
            .await
            .unwrap();

        assert_eq!(reviewer.as_str(), "ses_2");
        assert_eq!(
            driver.spawned,
            [(
                "ses_1".to_string(),
                "KB-7 Spec SPEC-REVIEWER".to_string(),
                ThinkingLevel::High
            )]
        );
    }

    #[tokio::test]
    async fn session_available_reports_existence_and_archival_fail_soft() {
        // add-session-recovery D1: available = exists + not archived; the
        // check is a fail-soft bool (never an error), and every check is
        // recorded — the reconnect path keys off it.
        let mut driver = RecordingDriver::new();
        let live = driver.create_session("KB-7 Brief KANBYTE").await.unwrap();
        let gone = driver.create_session("KB-7 gone").await.unwrap();
        driver.mark_unavailable(gone.as_str());

        assert!(
            driver.session_available(&live).await,
            "an unmarked session reads available"
        );
        assert!(
            !driver.session_available(&gone).await,
            "a marked session reads unavailable"
        );
        assert!(
            !driver.session_available(&SessionId::new("ses_missing")).await,
            "an unknown session reads unavailable (fail-soft)"
        );
        assert_eq!(driver.availability_checked, ["ses_1", gone.as_str(), "ses_missing"]);
    }

    #[tokio::test]
    async fn the_trait_is_substitutable_across_adapters() {
        // The same generic lifecycle code runs against any implementation —
        // the swap pattern from B8, generic instead of `dyn` because the port
        // is async (see the module docs).
        let mut recording = RecordingDriver::new();
        let (owner, sub) = roster_lifecycle(&mut recording).await;
        assert_eq!(owner.as_str(), "ses_1");
        assert_eq!(sub.as_str(), "ses_2");
        assert_eq!(recording.spawned.len(), 1);
    }
}
