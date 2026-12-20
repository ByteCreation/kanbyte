//! Stage prompt persistence: versioned rows in the `stage_prompts` table
//! (agent-integration R5; task 4.6). Each edit appends a new version and the
//! unique index on `(stage, version)` is the DB-backed guard against a
//! duplicated or re-numbered version. There is no edit or delete path: prior
//! versions stay readable forever.

use laravel::db;
use laravel::model::create;

use crate::domain;
use crate::infra::sqlite::mapping;
use crate::models::StagePrompt;

/// One stored prompt version.
#[derive(Clone, Debug)]
pub struct StagePromptView {
    pub db_id: i64,
    pub stage: domain::Stage,
    pub version: i64,
    pub content: String,
}

fn from_model(row: &StagePrompt) -> StagePromptView {
    StagePromptView {
        db_id: row.id,
        stage: mapping::stage_from_db(row.stage),
        version: row.version,
        content: row.content.clone(),
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StagePromptRepository;

impl StagePromptRepository {
    /// Appends the next version for a stage (numbered max + 1 inside a
    /// transaction) and returns the stored row.
    pub async fn append(&self, stage: domain::Stage, content: &str) -> laravel::Result<StagePromptView> {
        db::transaction(async |_| {
            let next = StagePrompt::query()
                .filter(StagePrompt::stage.eq(mapping::stage_to_db(stage)))
                .max(StagePrompt::version)
                .await?
                .unwrap_or(0)
                + 1;
            let row = create!(StagePrompt {
                stage: mapping::stage_to_db(stage),
                version: next,
                content: content.to_string(),
            })
            .await?;
            Ok(from_model(&row))
        })
        .await
    }

    /// The latest version of a stage, or `None` when the stage has no prompt
    /// yet. Subsequent runs use this version.
    pub async fn latest(&self, stage: domain::Stage) -> laravel::Result<Option<StagePromptView>> {
        Ok(self.versions(stage).await?.into_iter().last())
    }

    /// All versions of a stage in append order, oldest first.
    pub async fn versions(&self, stage: domain::Stage) -> laravel::Result<Vec<StagePromptView>> {
        let rows = StagePrompt::query()
            .filter(StagePrompt::stage.eq(mapping::stage_to_db(stage)))
            .order_by(StagePrompt::version)
            .get()
            .await?;
        Ok(rows.iter().map(from_model).collect())
    }
}
