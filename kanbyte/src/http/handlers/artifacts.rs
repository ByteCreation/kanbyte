//! Artifact read handlers (Phase E-1b; task 5.1; artifacts-and-todos R1):
//! the ticket's current artifact version and the append-only version log.
//! Writes are the engine's business (stage execution + rework seeding); these
//! endpoints are read-only over [`ArtifactService::versions`]. Under the
//! single-ticket lifecycle a ticket owns one artifact PER STAGE, so the
//! read surface is keyed by the ticket's CURRENT stage — the artifact of the
//! stage the ticket stands on.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::artifacts::ArtifactService;
use crate::application::tickets::TicketService;
use crate::http::handlers::serializers::artifact_version_json;

/// `GET /api/tickets/{reference}/artifact` — the ticket's CURRENT artifact
/// version (the latest append of the ticket's current-stage artifact; versions
/// are immutable, so "current" is the last of the log). 404 when the ticket is
/// unknown or its current stage has no artifact version yet.
pub async fn show(Params(reference): Params<String>) -> laravel::Result<Json<Value>> {
    // The ticket must exist (404 from the ticket surface)...
    let ticket = TicketService::new().get(&reference).await?;
    let versions = ArtifactService::new().versions(&reference, ticket.stage).await?;
    let current = versions.last().ok_or_else(|| {
        laravel::abort_with(
            404,
            format!(
                "ticket {reference} has no {:?} stage artifact version yet",
                ticket.stage
            ),
        )
    })?;
    Ok(Json(json!({ "artifact": artifact_version_json(current) })))
}

/// `GET /api/tickets/{reference}/artifact/versions` — the ticket's
/// current-stage artifact version log: every immutable version, oldest first
/// (the append-only log, artifacts-and-todos R1). Empty list when the
/// current stage has no artifact yet.
pub async fn versions(Params(reference): Params<String>) -> laravel::Result<Json<Value>> {
    let ticket = TicketService::new().get(&reference).await?;
    let versions = ArtifactService::new().versions(&reference, ticket.stage).await?;
    Ok(Json(json!({
        "versions": versions.iter().map(artifact_version_json).collect::<Vec<_>>(),
    })))
}
