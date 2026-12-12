use laravel::prelude::*;

use crate::http::handlers::health;
use crate::http::middleware::security::HEALTH_PATH;

/// Bare routes: no session, no CSRF. /healthz is the only path read without a Cloudflare Access token.
pub fn routes(route: &mut Router) {
    route.get(HEALTH_PATH, health::show);
}
