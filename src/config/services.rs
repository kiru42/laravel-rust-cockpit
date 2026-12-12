use std::path::PathBuf;
use std::sync::Arc;

use laravel::config::{Env, Section};

use crate::calendar::{Event, Fixed, Source};

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// Notifications: cockpit-rust's own VAPID keys (made on first use) and the contact the push services see.
#[derive(Debug, Clone, Section)]
pub struct Push {
    #[env("PUSH_KEYS_FILE", default = "storage/app/vapid.json")]
    pub keys_file: PathBuf,
    #[env("PUSH_SUBJECT", default = "mailto:owner@example.com")]
    pub subject: String,
}

/// The agenda: none in production (no Google credentials yet); a fixed one only in tests (`CALENDAR=fixed`).
#[derive(Clone, Section)]
pub struct Calendar {
    #[env(with = read_source)]
    pub source: Option<Arc<dyn Source>>,
}

impl std::fmt::Debug for Calendar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Calendar")
            .field("source", &self.source.as_ref().map(|source| source.name()))
            .finish()
    }
}

fn read_source(env: &Env) -> Option<Arc<dyn Source>> {
    let get = |name: &str| env.get::<String>(name).unwrap_or_default();
    (get("CALENDAR") == "fixed" && get("APP_ENV") == "testing").then(|| {
        Arc::new(Fixed(vec![Event {
            title: "Réunion".into(),
            start: "19:00".into(),
            end: "20:00".into(),
            calendar: "Travail".into(),
        }])) as Arc<dyn Source>
    })
}

impl Calendar {
    /// The busy time the planner counts, when an agenda is plugged in.
    pub fn busy(&self) -> Option<crate::brain::Busy> {
        let source = self.source.clone()?;
        Some(Arc::new(move |day| crate::calendar::busy_minutes(&source.events(day))))
    }
}
