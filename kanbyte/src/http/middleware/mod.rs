mod handle_inertia_requests;
mod scoped_token_auth;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;
pub use scoped_token_auth::{authenticate_scoped_token, authenticated_actor, require_scope};

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
