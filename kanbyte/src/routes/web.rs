use laravel::prelude::*;

use crate::http::handlers::{board_page, settings_page, setup_page};

pub fn routes(route: &mut Router) {
    // The Board page (Phase F-1; board-ui R1): GET / renders the Inertia
    // `Board` page. The scaffold Welcome page retired with it — the board IS
    // the application's view (documented in docs/click-through-checklist.md).
    route.get("/", board_page::show);

    // The Settings page (add-settings-page task 6.1; board-ui): GET
    // /settings renders the Inertia `Settings` page — the board-header gear
    // affordance navigates here. Inline edits call the parity endpoints
    // (PUT/DELETE /api/settings/{key}) — no human-only write path.
    route.get("/settings", settings_page::show);

    // The first-start wizard (add-file-driven-config D6): GET /setup renders
    // it while kanbyte.env is MISSING (the redirect middleware sends web
    // requests here); GET /setup/skip acknowledges first start (writes the
    // empty file — the redirect stops; the board is never hard-gated). The
    // wizard's writes ride the parity settings endpoints; discovery rides
    // GET /api/models — no human-only path.
    route.get("/setup", setup_page::show);
    route.get("/setup/skip", setup_page::skip);

    route.fallback(async || laravel::abort(404));
}
