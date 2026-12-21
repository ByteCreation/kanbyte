use laravel::model::model;
use laravel::time::Timestamp;

/// A settings override row (add-settings-page D1): the db tier of the
/// resolution order (db override → env → built-in default). The `key` column
/// is the primary key — overrides only; env values and secrets never land
/// here (D5), and the change history lives in the append-only event log.
#[model]
pub struct Setting {
    #[key]
    pub key: String,
    pub value: String,
    /// Actor channel of the last write (the store's own audit stamp).
    pub updated_by: String,
    pub updated_at: Timestamp,
}
