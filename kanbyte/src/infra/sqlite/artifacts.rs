//! Artifact persistence: [`ArtifactView`] implements `domain::Artifact` over
//! rows in the `artifacts` / `artifact_versions` tables;
//! [`ArtifactRepository`] is the async write/read path.
//!
//! Versions are append-only (artifacts-and-todos R1): the repository's
//! `append_version` numbers the next version inside a transaction and the
//! unique index on `(artifact_id, version)` is the DB-backed guard against
//! duplicate or re-numbered appends. There is no edit or delete path.

use laravel::db;
use laravel::model::create;

use crate::domain::{self, ArtifactVersion as DomainArtifactVersion};
use crate::infra::sqlite::mapping;
use crate::models::{Artifact as ArtifactModel, ArtifactVersion as ArtifactVersionModel};

/// In-memory view of an artifact with its versions loaded; implements
/// `domain::Artifact`.
#[derive(Clone, Debug)]
pub struct ArtifactView {
    pub db_id: i64,
    pub ticket_reference: String,
    pub stage: domain::Stage,
    /// All versions in append order, oldest first.
    pub versions: Vec<DomainArtifactVersion>,
}

impl domain::Artifact for ArtifactView {
    fn ticket_reference(&self) -> &str {
        &self.ticket_reference
    }

    fn stage(&self) -> domain::Stage {
        self.stage
    }

    fn versions(&self) -> Vec<DomainArtifactVersion> {
        self.versions.clone()
    }

    fn append_version(&mut self, content: &str) -> DomainArtifactVersion {
        let version = DomainArtifactVersion::new(self.versions.len() as u32 + 1, content);
        self.versions.push(version.clone());
        version
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ArtifactRepository;

impl ArtifactRepository {
    /// Creates the artifact a ticket owns for one stage. The unique index on
    /// `(ticket_reference, stage)` enforces one artifact per stage per ticket
    /// (single-ticket lifecycle): a ticket accumulates up to six artifacts as
    /// it advances, and creating a second artifact for the same stage fails.
    pub async fn create(&self, ticket_reference: &str, stage: domain::Stage) -> laravel::Result<ArtifactView> {
        let row = create!(ArtifactModel {
            ticket_reference: ticket_reference.to_string(),
            stage: mapping::stage_to_db(stage),
        })
        .await?;
        Ok(ArtifactView {
            db_id: row.id,
            ticket_reference: row.ticket_reference,
            stage: mapping::stage_from_db(row.stage),
            versions: Vec::new(),
        })
    }

    pub async fn find(&self, db_id: i64) -> laravel::Result<Option<ArtifactView>> {
        match ArtifactModel::find(db_id).await? {
            Some(row) => Ok(Some(self.hydrate(&row).await?)),
            None => Ok(None),
        }
    }

    /// The artifact a ticket owns for `stage` with all its versions, or `None`
    /// when that stage's artifact does not exist yet.
    pub async fn find_by_ticket_and_stage(
        &self,
        ticket_reference: &str,
        stage: domain::Stage,
    ) -> laravel::Result<Option<ArtifactView>> {
        match ArtifactModel::query()
            .filter(ArtifactModel::ticket_reference.eq(ticket_reference))
            .filter(ArtifactModel::stage.eq(mapping::stage_to_db(stage)))
            .first()
            .await?
        {
            Some(row) => Ok(Some(self.hydrate(&row).await?)),
            None => Ok(None),
        }
    }

    /// Appends one immutable version (numbered max + 1 for this artifact) in
    /// a transaction and returns the reloaded view.
    pub async fn append_version(&self, artifact_db_id: i64, content: &str) -> laravel::Result<ArtifactView> {
        db::transaction(async |_| {
            let next = ArtifactVersionModel::query()
                .filter(ArtifactVersionModel::artifact_id.eq(artifact_db_id))
                .max(ArtifactVersionModel::version)
                .await?
                .unwrap_or(0)
                + 1;
            create!(ArtifactVersionModel {
                artifact_id: artifact_db_id,
                version: next,
                content: content.to_string(),
            })
            .await?;
            Ok(())
        })
        .await?;
        self.find(artifact_db_id)
            .await?
            .ok_or_else(|| laravel::abort_with(404, "artifact row vanished during version append"))
    }

    async fn hydrate(&self, row: &ArtifactModel) -> laravel::Result<ArtifactView> {
        let versions = ArtifactVersionModel::query()
            .filter(ArtifactVersionModel::artifact_id.eq(row.id))
            .order_by(ArtifactVersionModel::version)
            .get()
            .await?;
        Ok(ArtifactView {
            db_id: row.id,
            ticket_reference: row.ticket_reference.clone(),
            stage: mapping::stage_from_db(row.stage),
            versions: versions
                .iter()
                .map(|version| DomainArtifactVersion::new(version.version as u32, version.content.clone()))
                .collect(),
        })
    }
}
