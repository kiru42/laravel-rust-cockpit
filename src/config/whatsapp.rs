use std::path::PathBuf;

use laravel::config::{Env, Section};

/// WhatsApp: no real client yet (the library is to choose by the owner). Off by default; the fake client with
/// fictional chats only outside production (`WHATSAPP_CLIENT=fake` with `APP_ENV` testing or local).
#[derive(Debug, Clone, Section)]
pub struct WhatsApp {
    #[env(with = read_fake)]
    pub fake: bool,
    #[env("WHATSAPP_DIR", default = "storage/whatsapp")]
    pub dir: PathBuf,
}

fn read_fake(env: &Env) -> Option<bool> {
    let get = |name: &str| env.get::<String>(name).unwrap_or_default();
    Some(get("WHATSAPP_CLIENT") == "fake" && matches!(get("APP_ENV").as_str(), "testing" | "local"))
}
