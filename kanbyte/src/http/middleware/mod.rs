mod first_start;
mod handle_inertia_requests;
mod scoped_token_auth;
mod theme_share;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use first_start::first_start_redirect;
pub use handle_inertia_requests::HandleInertiaRequests;
pub use scoped_token_auth::{authenticate_scoped_token, authenticated_actor, require_scope};
pub use theme_share::share_theme;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
