use laravel::http::{IntoResponse, Next, Redirect, Request, Response, middleware};

use crate::application::settings::SettingsService;
use crate::infra::conf;

/// The first-start soft gate (add-file-driven-config D6): while kanbyte.env is
/// MISSING, web requests redirect to the `/setup` wizard — the file is the
/// first-start marker. SKIPPABLE (the wizard's skip writes the file =
/// acknowledges) and the board is NEVER hard-gated — the RECONCILED reading
/// (enforce-config-dependencies §Reconciliation): the interface never forces
/// a route — browsing/viewing is ALWAYS free; only config-DEPENDENT actions
/// + saves block, each with clear sign-posting (ticket creation + dependent
/// config saves refuse until essential config is set — this SUPERSEDES the
/// "writing a brief needs no agent config" reading). Agent readiness stays
/// owned by the `live_spawn` gate + the spawn-time warnings.
///
/// The one-shot first-load migration runs HERE (claim-guarded inside the
/// service): an instance carrying db overrides or env settings keys gets its
/// kanbyte.env at the first web request — `present()` then holds and the
/// redirect never fires for them (the dev instance is unaffected). A fresh
/// install with neither lands on the wizard.
///
/// Excluded: `/setup` (+ its sub-paths), the health endpoint `/up`, and the
/// static assets — the gate must never trap the escape hatch or the health
/// check. Appended FIRST in the web chain so the redirect happens before the
/// page renders (a 302 carries no Inertia root view).
#[middleware]
pub async fn first_start_redirect(request: Request, next: Next) -> laravel::Result<Response> {
    let path = request.path();
    if path == "/setup"
        || path.starts_with("/setup/")
        || path == "/up"
        || path.starts_with("/build/")
        || path == "/favicon.ico"
        || path == "/robots.txt"
    {
        return Ok(next.run(request).await);
    }

    SettingsService::new().ensure_first_start().await?;
    if conf::present() {
        return Ok(next.run(request).await);
    }

    Ok(Redirect::to("/setup").into_response())
}
