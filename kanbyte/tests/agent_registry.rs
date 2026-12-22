//! add-agent-registry task 2.2 — the sqlite [`SqliteAgentRepository`]
//! adapter's integration tests against the real test database: the same trait
//! contract the in-memory fake carries (CRUD round-trips, unique-name
//! rejection, enabled filtering, unknown-name behavior), exercised through the
//! domain trait with the real migrations + rows.
//!
//! The trait is async, so the adapter is substituted GENERICALLY (the B8 swap
//! pattern) — the lifecycle helper is the same code the domain module's fake
//! tests drive, pointed at sqlite.

use laravel::Application;

use app::domain::{AgentRegistryEntry, AgentRepository, AgentRepositoryError};
use app::infra::sqlite::agent_registry::SqliteAgentRepository;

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
/// `AgentRepository` — here against the real sqlite adapter.
async fn registry_roundtrip<R: AgentRepository + ?Sized>(repo: &R) {
    let created = repo
        .create(&entry("spec-writer", true))
        .await
        .expect("the first registration succeeds");
    assert_eq!(created.name, "spec-writer");
    assert!(created.enabled);

    // The unknown-name behavior: reads are `None`/`false`, not errors.
    assert!(repo.get("nobody").await.unwrap().is_none());
    assert!(repo.update("nobody", &entry("nobody", true)).await.unwrap().is_none());
    assert!(!repo.remove("nobody").await.unwrap());

    // CRUD round-trip: the entry reads back through get + both lists.
    assert_eq!(repo.get("spec-writer").await.unwrap(), Some(created.clone()));
    assert_eq!(repo.list().await.unwrap(), vec![created.clone()]);
    assert_eq!(repo.list_enabled().await.unwrap(), vec![created.clone()]);

    // Update replaces the fields (name, role, model, icon, enabled).
    let updated = AgentRegistryEntry {
        role: "reviewer".to_string(),
        model: Some("llama-local/qwen4".to_string()),
        icon: Some("spark".to_string()),
        enabled: false,
        ..created.clone()
    };
    let updated = repo
        .update("spec-writer", &updated)
        .await
        .unwrap()
        .expect("the row exists");
    assert_eq!(updated, updated_entry());
    assert_eq!(repo.get("spec-writer").await.unwrap(), Some(updated));

    // Remove takes the row; the name reads as unknown afterwards.
    assert!(repo.remove("spec-writer").await.unwrap());
    assert!(repo.get("spec-writer").await.unwrap().is_none());
    assert!(repo.list().await.unwrap().is_empty());
    // Removing again is `false`, not an error.
    assert!(!repo.remove("spec-writer").await.unwrap());
}

fn updated_entry() -> AgentRegistryEntry {
    AgentRegistryEntry {
        name: "spec-writer".to_string(),
        role: "reviewer".to_string(),
        model: Some("llama-local/qwen4".to_string()),
        icon: Some("spark".to_string()),
        enabled: false,
    }
}

#[laravel::test]
async fn the_sqlite_adapter_carries_the_registry_contract(_app: Application) {
    let repo = SqliteAgentRepository;
    registry_roundtrip(&repo).await;
}

#[laravel::test]
async fn a_duplicate_name_is_refused_against_the_real_store(_app: Application) {
    let repo = SqliteAgentRepository;
    repo.create(&entry("spec-writer", true)).await.unwrap();

    let error = repo.create(&entry("spec-writer", false)).await.unwrap_err();
    assert_eq!(error, AgentRepositoryError::DuplicateName("spec-writer".to_string()));
    assert_eq!(repo.list().await.unwrap().len(), 1, "the refused create stored nothing");

    // A different name is fine — the rule is per-name uniqueness.
    repo.create(&entry("task-builder", true)).await.unwrap();
    assert_eq!(repo.list().await.unwrap().len(), 2);
}

#[laravel::test]
async fn enabled_filtering_separates_the_pool_from_the_full_list(_app: Application) {
    let repo = SqliteAgentRepository;
    repo.create(&entry("alpha", true)).await.unwrap();
    repo.create(&entry("beta", false)).await.unwrap();
    repo.create(&entry("gamma", true)).await.unwrap();

    // The full list carries every entry in name order (the settings Agents
    // group renders disabled rows too)...
    let all = repo.list().await.unwrap();
    assert_eq!(
        all.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        ["alpha", "beta", "gamma"]
    );
    // ...the pool carries the enabled entries only.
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

#[laravel::test]
async fn the_adapter_maps_the_entry_fields_faithfully(_app: Application) {
    let repo = SqliteAgentRepository;
    let created = repo
        .create(&AgentRegistryEntry {
            name: "pinned".to_string(),
            role: "the builder".to_string(),
            model: Some("llama-local/qwen3-coder".to_string()),
            icon: Some("https://example.dev/agent.png".to_string()),
            enabled: true,
        })
        .await
        .unwrap();

    // Every field round-trips through the real columns (the pin the Go-time
    // chain consumes, the icon the client resolves).
    let read = repo.get("pinned").await.unwrap().expect("the row exists");
    assert_eq!(read, created);
    assert_eq!(read.model.as_deref(), Some("llama-local/qwen3-coder"));
    assert_eq!(read.icon.as_deref(), Some("https://example.dev/agent.png"));

    // Unset pins/icons read as `None` (the resolution chain falls through).
    let plain = repo.create(&entry("plain", true)).await.unwrap();
    assert!(plain.model.is_none());
    assert!(plain.icon.is_none());
}
