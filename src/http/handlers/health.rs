use laravel::prelude::*;
use serde_json::{Value, json};

/// The release, set at build time by the deploy script (`COCKPIT_VERSION=<date>-<sha>`); otherwise the crate version.
pub const VERSION: &str = match option_env!("COCKPIT_VERSION") {
    Some(version) => version,
    None => concat!("dev-", env!("CARGO_PKG_VERSION")),
};

pub async fn show() -> Json<Value> {
    Json(json!({ "status": "ok", "version": VERSION }))
}
