use laravel::http::{Next, Request, Response, middleware};

use crate::application::settings::SettingsService;

/// Shares the server-rendered theme (add-settings-page D3) with every view of
/// the request: the blocking head script in `resources/views/app.html`
/// applies it to `<html>` BEFORE first paint (db override → OS preference →
/// light — the client-side half of the resolution). Read PER REQUEST (D4 —
/// no caching): a theme write is visible on the next page load.
///
/// Fail-soft: a settings-store failure warns and shares `None` (the head
/// script falls back to the OS preference) — a broken settings table must not
/// brick every page render; the settings page itself still refuses loudly.
#[middleware]
pub async fn share_theme(request: Request, next: Next) -> laravel::Result<Response> {
    let theme = match SettingsService::new().theme().await {
        Ok(theme) => theme,
        Err(error) => {
            tracing::warn!("the theme share failed — the head script falls back to the OS preference: {error}");
            None
        }
    };
    laravel::view::share("theme", theme);
    Ok(next.run(request).await)
}
