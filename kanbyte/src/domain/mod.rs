//! Domain layer: trait-first module boundaries (design decision 13).
//!
//! Domain traits are defined here (filled in Phase B, tasks §2) before any
//! business logic; application services depend on these traits, and infra
//! adapters only implement them — the dependency direction never inverts.
