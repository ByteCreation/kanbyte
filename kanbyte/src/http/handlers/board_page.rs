//! Board page handler (Phase F-1; task 6.1; board-ui R1/R2/R7 display layer;
//! Phase F-2 additive `stalledTickets` prop for the F9 stall badge):
//! renders the Inertia `Board` page — the six stage columns, the tag-filter
//! vocabulary, and the per-ticket artifact/dependency data the card anatomy
//! reads.
//!
//! Thin client (design decision 9): every prop is assembled through the SAME
//! application services the API parity endpoints use — the stage-grouped
//! board via the shared [`board_columns`] (the one assembly `GET /api/board`
//! renders too), the todos via [`TodoService::list`] (the data
//! `GET /api/todos` serves), the dependency edges via the application
//! [`DependencyResolver`] — so the page and the API can never drift apart.
//! No board logic is duplicated here, and the page carries no UI-only state:
//! the tag filter is the `?tag=` query param (the same filter surface as
//! `GET /api/board?tag=`), and mutations (F-2's controls) will call the
//! parity endpoints directly.
//!
//! Decision 13: handler → application services only; props are JSON (the UI
//! never imports backend types).

use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::agent_registry::AgentRegistryService;
use crate::application::agent_supervisor::AgentSupervisorService;
use crate::application::dependencies::DependencyResolver;
use crate::application::settings::SettingsService;
use crate::application::tickets::TicketService;
use crate::application::todos::TodoService;
use crate::domain::{AgentRun, DependencyTarget, SettingKey, TodoId};
use crate::http::handlers::board::BoardFilters;
use crate::http::handlers::serializers::{agent_json, board_columns, run_summary_json, todo_json};
use crate::infra::sqlite::runs::AgentRunRepository;

/// `GET /[?tag=…]` — the Board page. Props:
///
/// - `board` — the stage columns (identical shape to `GET /api/board`),
/// - `tags` — the full agent-generated tag vocabulary (unfiltered: a tag
///   filter hides cards, but the filter chips keep listing every tag),
/// - `activeTag` — the currently applied `?tag=` filter (null when none),
/// - `todos` — each ticket's artifact rows (`todo-{n}` items with their
///   status and assigned agent), keyed by ticket reference,
/// - `dependencies` — the dependency edges gating each ticket's todos
///   (todo→todo and todo→ticket), keyed by ticket reference; absent for
///   tickets without edges,
/// - `stalledTickets` — the tickets whose agent run the supervisor sweep has
///   marked stalled (Phase F-2; the F9 stall badge — derived display state,
///   NOT a new endpoint; read through the application supervisor service).
/// - `agents` — the agent registry (add-agent-registry D1/D3; single fetch):
///   every entry with its name/role/icon/enabled — the card Assign dropdown
///   lists the ENABLED names, the card avatar resolves each ticket's
///   `assigned_agent` icon from the same list (gap G4 closure). The ticket
///   cards themselves carry `assigned_agent` through the shared
///   [`board_columns`] (the one assembly `GET /api/board` renders too).
/// - `runs` — each ticket's agent-run summaries (add-session-recovery D6;
///   single fetch, the registry-icon-map pattern — no N+1), keyed by ticket
///   reference, owning run first: the launch menu's per-run lines. LIVE
///   session availability is deliberately NOT here — the reconnect endpoint
///   probes it server-side at action time.
/// - `opencodeApiUrl` / `opencodeModel` — the launch menu's read-only endpoint
///   display (D7: the single global endpoint — no per-session choice) and the
///   global default model (the pin chain's last explicit tier).
/// - `essentialConfigIncomplete` — enforce-config-dependencies: true while
///   the essential-config subset (`SettingKey::ESSENTIAL` — project_dir
///   today) is unset; the board's guidance dialog + the amber header
///   indicator + the New Brief sign-post key off it (display state — the
///   parity doors enforce the rest).
pub async fn show(Query(filters): Query<BoardFilters>) -> laravel::Result<Page> {
    let service = TicketService::new();

    // The vocabulary comes from the UNFILTERED active list (inactive tickets
    // are excluded everywhere — the board service filters them).
    let all = service.board(None).await?;
    let mut tags: Vec<String> = all.iter().flat_map(|ticket| ticket.tags.iter().cloned()).collect();
    tags.sort();
    tags.dedup();

    // The displayed board reuses the API's assembly (one board logic — the
    // shared `board_columns` groups the service's ordered ticket list into
    // the six stage columns, empty columns included; the API handler wraps
    // the same list in its `{ board: … }` envelope).
    let visible = match filters.tag.as_deref() {
        None => all,
        Some(tag) => service.board(Some(tag)).await?,
    };
    let board = board_columns(&visible);

    // Artifact rows (board-ui R2): every todo with its owning ticket — the
    // same resource `GET /api/todos` serves — grouped by ticket reference.
    let todo_items = TodoService::new().list().await?;
    let mut todos: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut todo_ids: BTreeMap<String, Vec<TodoId>> = BTreeMap::new();
    for item in &todo_items {
        if let Some(reference) = item.ticket_reference.as_deref() {
            todos.entry(reference.to_string()).or_default().push(todo_json(item));
            todo_ids
                .entry(reference.to_string())
                .or_default()
                .push(item.todo.id.clone());
        }
    }

    // The reference/dependencies element (board-ui R2): the ticket's own
    // `KB-{n}` reference plus the dependency edges gating its todos. The
    // schema carries dependencies at the todo level (todo→todo within a
    // ticket, todo→ticket), so the element lists those edges — read through
    // the application resolver (decision 13: handler → application service).
    let resolver = DependencyResolver::new();
    let mut dependencies: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for ticket in &visible {
        let Some(ids) = todo_ids.get(&ticket.reference) else {
            continue;
        };
        let mut edges = Vec::new();
        for id in ids {
            for target in resolver.prerequisites(id).await? {
                edges.push(json!({
                    "blocked": id.as_str(),
                    "target": match target {
                        DependencyTarget::Todo(prerequisite) => prerequisite.as_str().to_string(),
                        DependencyTarget::Ticket(reference) => reference,
                    },
                }));
            }
        }
        if !edges.is_empty() {
            dependencies.insert(ticket.reference.clone(), edges);
        }
    }

    // The F9 stall badge (Phase F-2; agent-integration R6): derived display
    // state — the tickets whose agent run the sweep has marked stalled. Read
    // through the application supervisor service (decision 13); NOT a new
    // endpoint (parity matrix, F9 row) — the badge rides the board page and
    // the SSE-driven reloads keep it live.
    let mut stalled_tickets: Vec<String> = AgentSupervisorService::new()
        .stalled_runs()
        .await?
        .iter()
        .map(|run| run.ticket_reference().to_string())
        .collect();
    stalled_tickets.sort();
    stalled_tickets.dedup();

    // The agent registry (add-agent-registry; single fetch): every entry
    // rides the page — the Assign dropdown filters to the enabled names, the
    // card avatars resolve icons by name from the same list (the ticket cards
    // carry `assigned_agent` through `board_columns` above).
    let agents: Vec<Value> = AgentRegistryService::new()
        .list()
        .await?
        .iter()
        .map(agent_json)
        .collect();

    // The launch menu's per-card run summaries (add-session-recovery D6):
    // every run in ONE fetch (the registry-icon-map pattern — no per-card
    // query), filtered to the displayed tickets, grouped by reference with
    // the OWNING run first (role `None` — a restart mints a fresh owning run
    // at a higher id, so spawn order alone would not guarantee it), then the
    // rest in spawn order.
    let visible_refs: std::collections::HashSet<String> =
        visible.iter().map(|ticket| ticket.reference.clone()).collect();
    let mut all_runs = AgentRunRepository.all().await?;
    all_runs.retain(|run| visible_refs.contains(&run.ticket_reference));
    all_runs.sort_by_cached_key(|run| (run.role.is_some(), run.db_id));
    let mut runs: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for run in &all_runs {
        runs.entry(run.ticket_reference.clone())
            .or_default()
            .push(run_summary_json(run));
    }

    // The launch menu's settings (D6/D7): the endpoint display is the single
    // global OpenCode URL, READ-ONLY (per-session endpoint choice is
    // multi-node routing — out of scope); the global default model is the
    // pin chain's last explicit tier, offered as a restart choice.
    let settings = SettingsService::new();
    let opencode_api_url = settings.opencode_api_url().await?;
    let opencode_model = settings.opencode_model().await?;

    // enforce-config-dependencies: the essential-config state — the board's
    // guidance dialog + the amber header indicator + the New Brief
    // sign-post key off it (data-driven: `SettingKey::ESSENTIAL` grows →
    // the condition follows; the same set the ticket door's guard reads).
    let mut essential_config_incomplete = false;
    for key in SettingKey::ESSENTIAL {
        if settings.resolve(*key).await?.value.is_none() {
            essential_config_incomplete = true;
            break;
        }
    }

    Ok(inertia::render(
        "Board",
        props! {
            board => board,
            tags => tags,
            activeTag => filters.tag,
            todos => todos,
            dependencies => dependencies,
            stalledTickets => stalled_tickets,
            agents => agents,
            runs => runs,
            opencodeApiUrl => opencode_api_url,
            opencodeModel => opencode_model,
            essentialConfigIncomplete => essential_config_incomplete,
        },
    ))
}
