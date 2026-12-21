//! Settings override store adapter (add-settings-page D1/D7): the db tier of
//! the resolution order, implementing the domain [`SettingsRepository`] trait
//! against the `settings` table (migration 2026_12_21_130000).
//!
//! The adapter implements the domain trait only — dependency direction never
//! inverts (decision 13). Overrides ONLY: env values never land here, and
//! secret keys are refused STRUCTURALLY upstream (D5 — the application service
//! never calls the store for a secret key, so no secret value can reach this
//! table even by mistake).

use laravel::db;
use laravel::model::row;

use crate::domain::{SettingOverride, SettingsRepository, SettingsStoreError};
use crate::models::Setting as SettingModel;

fn fail(error: laravel::Error) -> SettingsStoreError {
    SettingsStoreError::Failed(error.to_string())
}

/// The sqlite settings store. `key` is the primary key, so a write is a
/// single-statement upsert (SQLite detects the conflict on the PK).
#[derive(Clone, Copy, Debug, Default)]
pub struct SqliteSettingsRepository;

impl SettingsRepository for SqliteSettingsRepository {
    async fn get_override(&self, key: &str) -> Result<Option<String>, SettingsStoreError> {
        SettingModel::query()
            .filter(SettingModel::key.eq(key))
            .first()
            .await
            .map(|found| found.map(|row| row.value))
            .map_err(fail)
    }

    async fn set_override(&self, key: &str, value: &str, updated_by: &str) -> Result<(), SettingsStoreError> {
        db::transaction(async |_| {
            SettingModel::upsert(
                row!([SettingModel {
                    key: key.to_string(),
                    value: value.to_string(),
                    updated_by: updated_by.to_string(),
                }]),
                [SettingModel::key],
                [SettingModel::value, SettingModel::updated_by],
            )
            .await?;
            Ok(())
        })
        .await
        .map_err(fail)
    }

    async fn clear_override(&self, key: &str) -> Result<(), SettingsStoreError> {
        // The row is hard-removed here — the override store is current-state
        // by design (D1): the change history lives in the append-only event
        // log (`config_changed`), so the store never carries superseded rows.
        db::transaction(async |_| {
            SettingModel::query().filter(SettingModel::key.eq(key)).delete().await?;
            Ok(())
        })
        .await
        .map_err(fail)
    }

    async fn list_overrides(&self) -> Result<Vec<SettingOverride>, SettingsStoreError> {
        let rows = SettingModel::query()
            .order_by(SettingModel::key)
            .get()
            .await
            .map_err(fail)?;
        Ok(rows
            .iter()
            .map(|row| SettingOverride {
                key: row.key.clone(),
                value: row.value.clone(),
                updated_by: row.updated_by.clone(),
            })
            .collect())
    }
}
