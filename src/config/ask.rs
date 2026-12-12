use laravel::config::{Env, Section};

use crate::ask::{Claude, Engine, Fake};

/// « Demander au brain »: the engine (off unless a key file is given; a fake only in tests), the hourly limit and the
/// month's paid spend cap.
#[derive(Debug, Clone, Section)]
pub struct Ask {
    #[env(with = read_engine)]
    pub engine: Option<EngineSettings>,
    #[env("ASK_CAP_CENTS", default = 500)]
    pub cap_cents: u32,
    #[env("ASK_PER_HOUR", default = 20)]
    pub per_hour: u32,
}

#[derive(Debug, Clone)]
pub enum EngineSettings {
    Claude { key_file: String, model: String },
    Fake { text: String },
}

fn read_engine(env: &Env) -> Option<EngineSettings> {
    let get = |name: &str| env.get::<String>(name).unwrap_or_default();
    if get("ASK_ENGINE") == "fake" && get("APP_ENV") == "testing" {
        return Some(EngineSettings::Fake {
            text: get("ASK_FAKE_TEXT"),
        });
    }
    let key_file = get("ASK_CLAUDE_KEY_FILE");
    (!key_file.is_empty()).then(|| EngineSettings::Claude {
        key_file,
        model: get("ASK_CLAUDE_MODEL"),
    })
}

impl Ask {
    pub fn cap_usd(&self) -> f64 {
        f64::from(self.cap_cents) / 100.0
    }

    pub fn engine(&self) -> Option<Engine> {
        Some(match self.engine.as_ref()? {
            EngineSettings::Claude { key_file, model } => Engine::Claude(Claude {
                key_file: key_file.clone(),
                model: model.clone(),
                base_url: String::new(),
            }),
            EngineSettings::Fake { text } => Engine::Fake(Fake::new(text)),
        })
    }
}
