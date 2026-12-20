//! API routes (Phase E-1a; task 5.1 + 5.3): the parity surface — every UI
//! capability and every agent action is ONE endpoint here (design decision
//! 9: the UI is a thin client over the API; there is no privileged
//! human-only path).
//!
//! Auth (scoped-token middleware, task 5.3): every route below the group
//! runs [`authenticate_scoped_token`] — no bearer token ⇒ the HumanUi
//! channel (single user, no login — gap G5); a valid scoped token ⇒ its
//! agent channel; invalid/revoked ⇒ 401. Each route then requires its
//! resource scope via [`require_scope`] — insufficient scope ⇒ 403. The
//! web/Inertia group is untouched (the middleware is attached HERE, not
//! globally), so UI pages still render.
//!
//! `/api/version` stays outside the auth group (framework demo route).

use laravel::prelude::*;
use serde_json::json;

use crate::application::tokens::Scope;
use crate::http::handlers::{board, history, pipeline, tickets, todos, tokens};
use crate::http::middleware::{authenticate_scoped_token, require_scope};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.middleware(authenticate_scoped_token).group(|route| {
        // --- Scoped tokens (task 5.3) -------------------------------------
        route
            .get("/tokens", tokens::index)
            .middleware(require_scope(Scope::TokensAdmin));
        route
            .post("/tokens", tokens::store)
            .middleware(require_scope(Scope::TokensAdmin));
        route
            .delete("/tokens/{id}", tokens::revoke)
            .middleware(require_scope(Scope::TokensAdmin));

        // --- Tickets (task 5.1; ticket-lifecycle R1/R4/R5) ----------------
        route
            .get("/tickets", tickets::index)
            .middleware(require_scope(Scope::TicketsRead));
        route
            .post("/tickets", tickets::store)
            .middleware(require_scope(Scope::TicketsWrite));
        route
            .get("/tickets/{reference}", tickets::show)
            .middleware(require_scope(Scope::TicketsRead));
        route
            .patch("/tickets/{reference}", tickets::update)
            .middleware(require_scope(Scope::TicketsWrite));
        route
            .delete("/tickets/{reference}", tickets::destroy)
            .middleware(require_scope(Scope::TicketsWrite));
        route
            .post("/tickets/{reference}/restore", tickets::restore)
            .middleware(require_scope(Scope::TicketsWrite));
        // Review-link prompt channel (board-ui R4/F8).
        route
            .post("/tickets/{reference}/review-prompt", tickets::review_prompt)
            .middleware(require_scope(Scope::TicketsWrite));

        // --- Pipeline triggers + green-light gate (task 5.1) --------------
        // board-ui R5 green-light control parity endpoint.
        route
            .post("/tickets/{reference}/green-light", pipeline::green_light)
            .middleware(require_scope(Scope::TicketsWrite));
        route
            .post("/tickets/{reference}/create-spec", pipeline::create_spec)
            .middleware(require_scope(Scope::PipelineTrigger));
        route
            .post("/tickets/{reference}/create-tasks", pipeline::create_tasks)
            .middleware(require_scope(Scope::PipelineTrigger));
        route
            .post("/tickets/{reference}/go", pipeline::go)
            .middleware(require_scope(Scope::PipelineTrigger));
        route
            .post("/tickets/{reference}/brief-restart", pipeline::brief_restart)
            .middleware(require_scope(Scope::PipelineTrigger));

        // --- Todos (task 5.1; artifacts-and-todos R2/R3; board-ui R6) -----
        route
            .get("/todos", todos::index)
            .middleware(require_scope(Scope::TodosRead));
        route
            .patch("/todos/{todo_id}/status", todos::update_status)
            .middleware(require_scope(Scope::TodosWrite));
        route
            .post("/todos/{todo_id}/pause", todos::pause)
            .middleware(require_scope(Scope::TodosWrite));
        route
            .post("/todos/{todo_id}/resume", todos::resume)
            .middleware(require_scope(Scope::TodosWrite));
        route
            .post("/todos/{todo_id}/message", todos::send_message)
            .middleware(require_scope(Scope::TodosWrite));

        // --- History + board (task 5.1) -----------------------------------
        route
            .get("/tickets/{reference}/history", history::show)
            .middleware(require_scope(Scope::TicketsRead));
        route
            .get("/board", board::index)
            .middleware(require_scope(Scope::TicketsRead));
    });
}
