//! API routes (Phase E-1a; task 5.1 + 5.3): the parity surface — every UI
//! capability and every agent action is ONE endpoint here (design decision
//! 9: the UI is a thin client over the API; there is no privileged
//! human-only path).
//!
//! Phase E-1b completes the surface (task 5.1): the stage-outcome endpoints
//! (review/test outcome + execution-complete), artifact reads, stage-prompt
//! reads, the agent heartbeat, and the SSE event stream. add-stage-prompt-
//! files replaces the prompt reads with the file-resolved surface and adds
//! the two write endpoints (`prompts:write`).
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
//!
//! Phase E-2 follow-up (adjudicated E2-FLAG-1): the update-prompt endpoint —
//! the board-ui R3 Update control's dedicated parity endpoint (a prompt to
//! the agent executing the ticket, distinct from the R4 review-prompt
//! channel).
//!
//! add-settings-page (D2): the settings family — `GET /api/settings` and
//! `PUT`/`DELETE /api/settings/{key}` behind `settings:read`/`settings:write`;
//! the settings page and agents share these endpoints (no human-only path).

use laravel::prelude::*;
use serde_json::json;

use crate::application::tokens::Scope;
use crate::http::handlers::{
    agent_runs, agents, artifacts, board, events, history, models, pipeline, prompts, settings, settings_flush,
    settings_picker, tickets, todos, tokens,
};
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
        // Update control parity endpoint (board-ui R3/F3; adjudicated
        // E2-FLAG-1 — a dedicated endpoint, not a review-prompt reuse: the
        // event detail distinguishes an update instruction from a review
        // request).
        route
            .post("/tickets/{reference}/update-prompt", tickets::update_prompt)
            .middleware(require_scope(Scope::TicketsWrite));
        // Assign control parity endpoint (add-agent-registry D3; board-ui):
        // sets or clears the ticket's assigned agent (tickets:write — the
        // assignment IS ticket state; the `agent_assigned` event rides the
        // ticket's History).
        route
            .post("/tickets/{reference}/assign-agent", tickets::assign_agent)
            .middleware(require_scope(Scope::TicketsWrite));
        // Session recovery (add-session-recovery D2; board-ui launch menu):
        // reconnect restores the binding of a still-available session,
        // restart re-pairs a fresh one — both tickets:write (no new scope);
        // the `session_recovered` events ride the ticket's History.
        route
            .post("/tickets/{reference}/reconnect-session", tickets::reconnect_session)
            .middleware(require_scope(Scope::TicketsWrite));
        route
            .post("/tickets/{reference}/restart-session", tickets::restart_session)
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
        // Stage-outcome endpoints (Phase E-1b; pipeline-orchestration R3/R4):
        // the agent API drives the pipeline past Review/Test to Done.
        route
            .post("/tickets/{reference}/review-outcome", pipeline::review_outcome)
            .middleware(require_scope(Scope::PipelineTrigger));
        route
            .post("/tickets/{reference}/test-outcome", pipeline::test_outcome)
            .middleware(require_scope(Scope::PipelineTrigger));
        route
            .post("/tickets/{reference}/execution-complete", pipeline::execution_complete)
            .middleware(require_scope(Scope::PipelineTrigger));

        // --- Artifacts (Phase E-1b; task 5.1; artifacts-and-todos R1) ------
        route
            .get("/tickets/{reference}/artifact", artifacts::show)
            .middleware(require_scope(Scope::TicketsRead));
        route
            .get("/tickets/{reference}/artifact/versions", artifacts::versions)
            .middleware(require_scope(Scope::TicketsRead));

        // --- Stage prompts (add-stage-prompt-files) -------------------------
        // Reads resolve the project file over the embedded stock; the writes
        // (prompts:write) touch the project's committed files. The versions
        // endpoint is retired — the project's git history is the version log.
        route
            .get("/prompts", prompts::index)
            .middleware(require_scope(Scope::PromptsRead));
        route
            .get("/prompts/{stage}", prompts::show)
            .middleware(require_scope(Scope::PromptsRead));
        route
            .put("/prompts/{stage}", prompts::update)
            .middleware(require_scope(Scope::PromptsWrite));
        route
            .post("/prompts/{stage}/restore-default", prompts::restore_default)
            .middleware(require_scope(Scope::PromptsWrite));

        // --- Agent runs (Phase E-1b; task 5.1; agent-integration R6) -------
        route
            .post("/agent-runs/{id}/heartbeat", agent_runs::heartbeat)
            .middleware(require_scope(Scope::RunsWrite));

        // --- Settings (add-settings-page D2; api-parity R4) ----------------
        // One state, two doors: the settings page and agents resolve and
        // write through these same endpoints — no human-only path.
        route
            .get("/settings", settings::index)
            .middleware(require_scope(Scope::SettingsRead));
        // Flush-cache (add-file-driven-config D3/D8): a focused sub-resource
        // (not a `{key}` CRUD verb) — re-reads kanbyte.env into the cache for
        // hand-edited files. Registered before the `{key}` routes; the methods
        // differ (POST vs PUT/DELETE), so there is no ambiguity.
        route
            .post("/settings/flush-cache", settings_flush::flush_cache)
            .middleware(require_scope(Scope::SettingsWrite));
        // Directory picker (enforce-config-dependencies Batch F): a focused
        // sub-resource (the flush-cache precedent) — the folder-icon button
        // beside the project_dir inputs spawns the platform's native directory
        // dialog server-side (browser-first is NOT POSSIBLE — design.md
        // §Batch F). Registered before the `{key}` routes (the same
        // literal-segment pattern; the methods differ, so no ambiguity).
        route
            .post("/settings/pick-folder", settings_picker::pick_folder)
            .middleware(require_scope(Scope::SettingsWrite));
        route
            .put("/settings/{key}", settings::store)
            .middleware(require_scope(Scope::SettingsWrite));
        route
            .delete("/settings/{key}", settings::destroy)
            .middleware(require_scope(Scope::SettingsWrite));

        // --- Model discovery (add-file-driven-config D8) -------------------
        // Proxies the OpenCode server's model listing + default through
        // kanbyte — the password stays env-only server-side, the browser never
        // calls OpenCode directly. settings:read: the first-start wizard and
        // the Settings page picker read the SAME door (api-parity R4).
        route
            .get("/models", models::index)
            .middleware(require_scope(Scope::SettingsRead));

        // --- Agent registry (add-agent-registry D1; api-parity R4) ---------
        // One state, two doors: the settings Agents group and agents read and
        // write through these same endpoints — no human-only path. The
        // available-agents pool is the enabled subset of the same registry.
        route
            .get("/agents", agents::index)
            .middleware(require_scope(Scope::AgentsRead));
        route
            .post("/agents", agents::store)
            .middleware(require_scope(Scope::AgentsWrite));
        route
            .patch("/agents/{name}", agents::update)
            .middleware(require_scope(Scope::AgentsWrite));
        route
            .delete("/agents/{name}", agents::destroy)
            .middleware(require_scope(Scope::AgentsWrite));

        // --- SSE event stream (Phase E-1b; task 5.1; design decision 4) ----
        // tickets:read: the stream IS the History timeline as push — the
        // timeline endpoint already reads under this scope (api-parity R4).
        route
            .get("/events/stream", events::stream)
            .middleware(require_scope(Scope::TicketsRead));

        // --- Todos (task 5.1; artifacts-and-todos R2/R3; board-ui R6) -----
        route
            .get("/todos", todos::index)
            .middleware(require_scope(Scope::TodosRead));
        // Todo creation (add-todo-creation D3): nested under the ticket —
        // creation is ABOUT the ticket (the flow populates the ticket's todo
        // items). Agent-driven: the UI has no "add todo" control.
        route
            .post("/tickets/{reference}/todos", todos::store)
            .middleware(require_scope(Scope::TodosWrite));
        // Description edit (add-todo-creation D3): flat — about the todo's
        // own resource (like /todos/{id}/status).
        route
            .patch("/todos/{todo_id}", todos::update)
            .middleware(require_scope(Scope::TodosWrite));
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
