use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, example_middleware, first_start_redirect, share_theme};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_views(|views, _| {
            // The theme floor (add-settings-page D3): null = unset (the head
            // script follows the OS preference). The `share_theme` middleware
            // overrides it per request with the db override — this global
            // share keeps `theme` defined even for renders that happen
            // outside the middleware chain (error pages).
            views.share("theme", Option::<String>::None);
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                // The first-start soft gate (add-file-driven-config D6) runs
                // FIRST: while kanbyte.env is missing, web requests redirect
                // to /setup (skippable — the board is never hard-gated).
                web.prepend(first_start_redirect)
                    .append(inertia::middleware(HandleInertiaRequests))
                    .append(share_theme)
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
