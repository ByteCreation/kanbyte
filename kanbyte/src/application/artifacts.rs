//! Artifact versioning service (task 4.3; D3): append-only versions on top of
//! the Phase C [`ArtifactRepository`] (artifacts-and-todos R1).
//!
//! A ticket owns one artifact PER STAGE (the repository's unique index on
//! `(ticket_reference, stage)` enforces that); the artifacts accumulate on the
//! one ticket as it advances through its stages. Versions are immutable once
//! written — regeneration appends a new version and never overwrites, and
//! every append is logged through the event hub as exactly one
//! `ArtifactVersionAppended` event.

use crate::application::event_log::EventLogService;
use crate::domain::{Actor, Artifact as ArtifactTrait, ArtifactVersion, EventKind, Stage};
use crate::infra::sqlite::artifacts::{ArtifactRepository, ArtifactView};

#[derive(Clone, Copy, Debug, Default)]
pub struct ArtifactService {
    artifacts: ArtifactRepository,
    events: EventLogService,
}

impl ArtifactService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append one immutable version to the ticket's `stage` artifact, creating
    /// the artifact on the first append for that stage (`stage` keys the
    /// artifact; the unique index keeps one artifact per ticket per stage, so
    /// repeat calls never duplicate the artifact row). Returns the reloaded
    /// view with the new version last; prior versions stay readable.
    pub async fn append_version(
        &self,
        ticket_reference: &str,
        stage: Stage,
        content: &str,
        actor: Actor,
    ) -> laravel::Result<ArtifactView> {
        let artifact = self.ensure_for(ticket_reference, stage).await?;
        let view = self.artifacts.append_version(artifact.db_id, content).await?;

        // Exactly one event per append, through the hub (task 4.1).
        let version = view.versions().len() as u32;
        self.events
            .record(
                ticket_reference,
                EventKind::ArtifactVersionAppended,
                actor,
                format!("{stage:?} v{version} appended"),
            )
            .await?;
        Ok(view)
    }

    /// All versions of the ticket's `stage` artifact, oldest first; empty when
    /// that stage's artifact does not exist yet.
    pub async fn versions(&self, ticket_reference: &str, stage: Stage) -> laravel::Result<Vec<ArtifactVersion>> {
        Ok(self
            .artifacts
            .find_by_ticket_and_stage(ticket_reference, stage)
            .await?
            .map(|artifact| artifact.versions)
            .unwrap_or_default())
    }

    /// The ticket's `stage` artifact, find-or-create (add-todo-creation D2):
    /// the public form of the helper `append_version` always used — todo
    /// creation ensures the ticket's current-stage artifact exists before
    /// attaching the todo (`todos.artifact_id` is NOT NULL). Same semantics as
    /// before, keyed per stage: the unique index keeps one artifact per ticket
    /// per stage, so repeat calls never duplicate the artifact row.
    pub async fn ensure_for(&self, ticket_reference: &str, stage: Stage) -> laravel::Result<ArtifactView> {
        match self.artifacts.find_by_ticket_and_stage(ticket_reference, stage).await? {
            Some(artifact) => Ok(artifact),
            None => self.artifacts.create(ticket_reference, stage).await,
        }
    }
}
