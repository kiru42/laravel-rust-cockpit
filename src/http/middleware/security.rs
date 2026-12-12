//! The middleware every request goes through: Cloudflare Access, the security headers, the refusal of writes sent by
//! another site, and the request log.

use std::time::Instant;

use laravel::container::Inject;
use laravel::http::{Method, Next, middleware};
use laravel::prelude::*;

use crate::access::{HEADER, Verifier};

/// Answers without a token, for GET and HEAD only.
pub const HEALTH_PATH: &str = "/healthz";

/// The app's own scripts, styles, fonts, images and requests only; no inline script (Inertia's page data is a
/// non-executed JSON block), no eval, never framed. React's style props go through the CSSOM, which style-src doesn't
/// restrict.
pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self'; \
    img-src 'self' data:; font-src 'self'; connect-src 'self'; manifest-src 'self'; worker-src 'self'; \
    object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

/// Every browser feature the cockpit never asks for.
const PERMISSIONS: &str = "camera=(), microphone=(), geolocation=(), payment=(), usb=(), serial=(), bluetooth=(), \
    hid=(), midi=(), magnetometer=(), gyroscope=(), accelerometer=(), display-capture=(), browsing-topics=()";

/// Refuses (403) every request without a valid Cloudflare Access token, except reading /healthz.
#[middleware]
pub async fn require_access(verifier: Inject<Verifier>, request: Request, next: Next) -> Response {
    if request.path() == HEALTH_PATH && matches!(request.method(), &Method::GET | &Method::HEAD) {
        return next.run(request).await;
    }
    if verifier.is_bypassed() {
        return next.run(request).await;
    }

    match verifier.verify(request.header(HEADER).unwrap_or_default()).await {
        Ok(_) => next.run(request).await,
        Err(refusal) => {
            tracing::warn!(reason = %refusal, ip = %request.ip(), path = request.path(), "access refused");
            forbidden()
        }
    }
}

/// Sets the cockpit's security headers on every answer: pages, files, refusals and errors.
#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    next.run(request).await.with_headers([
        ("content-security-policy", CONTENT_SECURITY_POLICY),
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
        ("referrer-policy", "same-origin"),
        ("cross-origin-opener-policy", "same-origin"),
        ("permissions-policy", PERMISSIONS),
        ("strict-transport-security", "max-age=31536000; includeSubDomains"),
    ])
}

/// Refuses (403) a write another site sent with the owner's session (CWE-352), before anything runs. The web group's
/// CSRF check stays on top of it.
#[middleware]
pub async fn same_site_writes(request: Request, next: Next) -> Response {
    if is_foreign_write(&request) {
        return forbidden();
    }
    next.run(request).await
}

/// One line per request: method, path (no query string), status, duration and client IP. Never a body, a header or
/// a token.
#[middleware]
pub async fn request_log(request: Request, next: Next) -> Response {
    let started = Instant::now();
    let (method, path, ip) = (request.method().clone(), request.path().to_owned(), request.ip());

    let response = next.run(request).await;
    if path != HEALTH_PATH {
        tracing::info!(
            method = %method,
            path = %path,
            status = response.status().as_u16(),
            duration_ms = started.elapsed().as_millis() as u64,
            ip = %ip,
            "request"
        );
    }
    response
}

fn forbidden() -> Response {
    (StatusCode::FORBIDDEN, "Forbidden").into_response()
}

/// A write a browser says comes from another site (Sec-Fetch-Site cross-site or same-site, or an Origin that isn't
/// this host). Reads are never refused; a write without those headers is no browser's.
fn is_foreign_write(request: &Request) -> bool {
    if matches!(request.method(), &Method::GET | &Method::HEAD | &Method::OPTIONS) {
        return false;
    }
    if matches!(request.header("sec-fetch-site"), Some("cross-site" | "same-site")) {
        return true;
    }
    let Some(origin) = request.header("origin") else {
        return false;
    };
    let origin_host = origin.split_once("://").map(|(_, rest)| rest.trim_end_matches('/'));
    origin_host != request.header("host")
}
