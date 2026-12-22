//! Agent registry domain (add-agent-registry; D1/D2): the named-agent
//! configuration registry port, written trait-first BEFORE any business logic
//! (decision 13).
//!
//! The registry is kanbyte's OWN state (D1), not the OpenCode server's agent
//! list: its own table, its own events (`agent_registry_changed`), its own
//! portability story. kanbyte never calls the server's agent endpoints — the
//! entry's `model` pin travels the already-wired session-creation body path,
//! and the icon is kanbyte-rendered.
//!
//! The port is async (the sqlite adapter is inherently async I/O), written in
//! the desugared `impl Future + Send` form the [`SettingsRepository`]
//! (super::settings) precedent uses, so futures are `Send` and the port stays
//! clippy-clean; it is NOT object-safe — adapters are substituted generically
//! (`R: AgentRepository`), which the in-module trait tests exercise. Pure:
//! std + internal types only, no framework/DB/HTTP types in signatures.

use std::fmt;
use std::future::Future;

/// Why an agent-registry call failed. Fail-closed: the application layer never
/// guesses; the message carries the cause for the caller (the service turns it
/// into a 500 — a store failure is never silently ignored).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentRepositoryError {
    /// The registry could not complete the call (a storage failure).
    Failed(String),
    /// The name is already taken (the unique-name rule, D2).
    DuplicateName(String),
}

impl fmt::Display for AgentRepositoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(message) => write!(f, "agent registry failure: {message}"),
            Self::DuplicateName(name) => write!(f, "an agent named {name} is already registered"),
        }
    }
}

impl std::error::Error for AgentRepositoryError {}

/// One registry entry — a named agent configuration (D2): `name` is the
/// unique assignment key, `role` the free label, `model` the optional
/// `providerID/modelID` pin the spawn consumes, `icon` the optional avatar
/// source (a glyph key or image URL, resolved client-side), and `enabled` the
/// pool flag (disabled entries stay queryable but leave the available-agents
/// pool and the board's Assign dropdown).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentRegistryEntry {
    pub name: String,
    pub role: String,
    pub model: Option<String>,
    pub icon: Option<String>,
    pub enabled: bool,
}

/// The agent registry port (add-agent-registry D1/D2): the available-agents
/// pool. `list` carries every entry (disabled included — the settings Agents
/// group renders them); `list_enabled` is the pool the Assign dropdown and
/// the pin chain consume. Names are unique (D2); an unknown name reads as
/// `None`/`false` rather than an error — the 404 mapping is the HTTP layer's.
pub trait AgentRepository {
    /// Every entry, in name order.
    fn list(&self) -> impl Future<Output = Result<Vec<AgentRegistryEntry>, AgentRepositoryError>> + Send;

    /// The enabled entries only, in name order — the available-agents pool
    /// (the board's Assign dropdown, the `agent.default_assigned` validation
    /// pool, and the Go-time pin lookup).
    fn list_enabled(&self) -> impl Future<Output = Result<Vec<AgentRegistryEntry>, AgentRepositoryError>> + Send;

    /// One entry by name, or `None` when the registry carries no such agent.
    fn get(&self, name: &str) -> impl Future<Output = Result<Option<AgentRegistryEntry>, AgentRepositoryError>> + Send;

    /// Registers a new entry. `Err(DuplicateName)` when the name is taken —
    /// the unique-name rule (D2), refused here so no caller can mint a second
    /// row under a live name.
    fn create(
        &self,
        entry: &AgentRegistryEntry,
    ) -> impl Future<Output = Result<AgentRegistryEntry, AgentRepositoryError>> + Send;

    /// Replaces an entry's fields (the whole-entry shape — the merge lives in
    /// the application service). `Ok(None)` when the name is unknown; the
    /// entry's `name` must match the keyed name.
    fn update(
        &self,
        name: &str,
        entry: &AgentRegistryEntry,
    ) -> impl Future<Output = Result<Option<AgentRegistryEntry>, AgentRepositoryError>> + Send;

    /// Removes an entry (hard delete — the registry is configuration, not
    /// ticket state; an assignment naming a removed agent degrades to the
    /// documented fallback, D3/D5). `Ok(false)` when the name is unknown.
    fn remove(&self, name: &str) -> impl Future<Output = Result<bool, AgentRepositoryError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In-memory fake: the trait contract's test double — a plain name-keyed
    /// store, exactly what the sqlite adapter must reproduce (create/get
    /// round-trip, unique-name rejection, enabled filtering, unknown-name
    /// behavior). The `Mutex` keeps the futures `Send` (the port's bound) with
    /// the guard scoped inside each method — no borrow lives across an await
    /// point.
    #[derive(Default)]
    struct InMemoryAgents {
        rows: std::sync::Mutex<Vec<AgentRegistryEntry>>,
    }

    impl AgentRepository for InMemoryAgents {
        async fn list(&self) -> Result<Vec<AgentRegistryEntry>, AgentRepositoryError> {
            let mut rows = self.rows.lock().unwrap();
            rows.sort_by(|a, b| a.name.cmp(&b.name));
            Ok(rows.clone())
        }

        async fn list_enabled(&self) -> Result<Vec<AgentRegistryEntry>, AgentRepositoryError> {
            Ok(self.list().await?.into_iter().filter(|entry| entry.enabled).collect())
        }

        async fn get(&self, name: &str) -> Result<Option<AgentRegistryEntry>, AgentRepositoryError> {
            let rows = self.rows.lock().unwrap();
            Ok(rows.iter().find(|entry| entry.name == name).cloned())
        }

        async fn create(&self, entry: &AgentRegistryEntry) -> Result<AgentRegistryEntry, AgentRepositoryError> {
            let mut rows = self.rows.lock().unwrap();
            if rows.iter().any(|existing| existing.name == entry.name) {
                return Err(AgentRepositoryError::DuplicateName(entry.name.clone()));
            }
            rows.push(entry.clone());
            Ok(entry.clone())
        }

        async fn update(
            &self,
            name: &str,
            entry: &AgentRegistryEntry,
        ) -> Result<Option<AgentRegistryEntry>, AgentRepositoryError> {
            let mut rows = self.rows.lock().unwrap();
            match rows.iter_mut().find(|existing| existing.name == name) {
                Some(row) => {
                    *row = entry.clone();
                    Ok(Some(entry.clone()))
                }
                None => Ok(None),
            }
        }

        async fn remove(&self, name: &str) -> Result<bool, AgentRepositoryError> {
            let mut rows = self.rows.lock().unwrap();
            let before = rows.len();
            rows.retain(|entry| entry.name != name);
            Ok(rows.len() != before)
        }
    }

    fn entry(name: &str, enabled: bool) -> AgentRegistryEntry {
        AgentRegistryEntry {
            name: name.to_string(),
            role: "executor".to_string(),
            model: None,
            icon: None,
            enabled,
        }
    }

    /// Adapter-agnostic registry lifecycle: the same code drives any
    /// `AgentRepository` (the swap pattern — generic because the port is
    /// async, see the module docs).
    async fn registry_roundtrip<R: AgentRepository + ?Sized>(repo: &R) {
        let created = repo
            .create(&entry("spec-writer", true))
            .await
            .expect("the first registration succeeds");
        assert_eq!(created.name, "spec-writer");

        // The unknown-name behavior: reads are `None`/`false`, not errors.
        assert!(repo.get("nobody").await.unwrap().is_none());
        assert!(repo.update("nobody", &entry("nobody", true)).await.unwrap().is_none());
        assert!(!repo.remove("nobody").await.unwrap());

        // CRUD round-trip: the entry reads back through get + both lists.
        assert_eq!(repo.get("spec-writer").await.unwrap(), Some(created.clone()));
        assert_eq!(repo.list().await.unwrap(), vec![created.clone()]);
        assert_eq!(repo.list_enabled().await.unwrap(), vec![created.clone()]);

        // Update replaces the fields; the name keys the row.
        let updated = AgentRegistryEntry {
            role: "reviewer".to_string(),
            model: Some("llama-local/qwen4".to_string()),
            ..created.clone()
        };
        let updated = repo
            .update("spec-writer", &updated)
            .await
            .unwrap()
            .expect("the row exists");
        assert_eq!(updated.role, "reviewer");
        assert_eq!(updated.model.as_deref(), Some("llama-local/qwen4"));
        assert_eq!(repo.get("spec-writer").await.unwrap(), Some(updated));

        // Remove takes the row; the name reads as unknown afterwards.
        assert!(repo.remove("spec-writer").await.unwrap());
        assert!(repo.get("spec-writer").await.unwrap().is_none());
        assert!(repo.list().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn crud_round_trips_through_the_registry() {
        let repo = InMemoryAgents::default();
        registry_roundtrip(&repo).await;
    }

    #[tokio::test]
    async fn the_trait_is_substitutable_across_adapters() {
        // The same generic lifecycle runs against any implementation — the B8
        // swap pattern, generic instead of `dyn` (async port).
        let repo = InMemoryAgents::default();
        registry_roundtrip(&repo).await;
    }

    #[tokio::test]
    async fn a_duplicate_name_is_refused() {
        let repo = InMemoryAgents::default();
        repo.create(&entry("spec-writer", true)).await.unwrap();

        let error = repo.create(&entry("spec-writer", false)).await.unwrap_err();
        assert_eq!(error, AgentRepositoryError::DuplicateName("spec-writer".to_string()));
        assert_eq!(repo.list().await.unwrap().len(), 1, "the refused create stored nothing");
    }

    #[tokio::test]
    async fn enabled_filtering_separates_the_pool_from_the_full_list() {
        let repo = InMemoryAgents::default();
        repo.create(&entry("alpha", true)).await.unwrap();
        repo.create(&entry("beta", false)).await.unwrap();
        repo.create(&entry("gamma", true)).await.unwrap();

        // The full list carries every entry (the settings Agents group
        // renders disabled rows too)...
        let all = repo.list().await.unwrap();
        assert_eq!(
            all.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            ["alpha", "beta", "gamma"]
        );
        // ...the pool carries the enabled entries only (name order).
        let pool = repo.list_enabled().await.unwrap();
        assert_eq!(
            pool.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            ["alpha", "gamma"]
        );

        // Disabling removes an entry from the pool without removing the row.
        let disabled = AgentRegistryEntry {
            enabled: false,
            ..repo.get("gamma").await.unwrap().unwrap()
        };
        repo.update("gamma", &disabled).await.unwrap();
        assert_eq!(repo.list_enabled().await.unwrap().len(), 1);
        assert_eq!(repo.list().await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn unknown_names_read_as_none_or_false_not_errors() {
        let repo = InMemoryAgents::default();
        repo.create(&entry("alpha", true)).await.unwrap();

        assert!(repo.get("ghost").await.unwrap().is_none());
        assert!(repo.update("ghost", &entry("ghost", true)).await.unwrap().is_none());
        assert!(!repo.remove("ghost").await.unwrap());
        assert_eq!(
            repo.list().await.unwrap().len(),
            1,
            "the unknown-name calls changed nothing"
        );
    }
}
