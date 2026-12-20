//! Application layer: domain services (design decision 13).
//!
//! Services orchestrate the domain traits defined in `crate::domain`,
//! keeping business logic independent of the framework and of infra adapters.
