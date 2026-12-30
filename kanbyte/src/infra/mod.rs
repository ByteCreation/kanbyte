//! Infrastructure adapters (design decision 13).
//!
//! Each adapter implements domain traits from `crate::domain`; nothing in
//! here may leak into the domain or application layers.

pub mod conf;
pub mod herdr;
pub mod opencode;
pub mod picker;
pub mod sqlite;
pub mod sse;
