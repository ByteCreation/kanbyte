use laravel::prelude::*;

use crate::http::handlers::board_page;

pub fn routes(route: &mut Router) {
    // The Board page (Phase F-1; board-ui R1): GET / renders the Inertia
    // `Board` page. The scaffold Welcome page retired with it — the board IS
    // the application's view (documented in docs/click-through-checklist.md).
    route.get("/", board_page::show);

    route.fallback(async || laravel::abort(404));
}
