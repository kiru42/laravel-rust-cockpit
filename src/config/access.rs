use std::fmt;
use std::str::FromStr;

use laravel::config::{Env, Section};

/// Who may come in. `Closed` (the default) refuses everything, `Bypass` lets everything in (local development on
/// 127.0.0.1 only), `Verify` checks the Cloudflare Access token of every request.
#[derive(Debug, Clone, Default)]
pub enum Mode {
    #[default]
    Closed,
    Bypass,
    Verify(Team),
}

/// The Access team (`https://<team>.cloudflareaccess.com`), the application's AUD tag and the allowed emails, lower
/// case. The AUD tag is never printed.
#[derive(Clone)]
pub struct Team {
    pub url: String,
    pub audience: String,
    pub allowed: Vec<String>,
}

impl fmt::Debug for Team {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Team")
            .field("url", &self.url)
            .field("audience", &"<hidden>")
            .field("allowed", &self.allowed)
            .finish()
    }
}

/// Reads `ACCESS_*`. A missing or unsafe setting is recorded on the environment, so the application refuses to start.
#[derive(Debug, Clone, Section)]
pub struct Access {
    #[env(with = read_mode)]
    pub mode: Mode,
}

const OWNER: &str = "owner@example.com";

fn read_mode(env: &Env) -> Option<Mode> {
    let app_env: String = env.get("APP_ENV").unwrap_or_else(|| "production".into());
    let host: String = env.get("SERVER_HOST").unwrap_or_default();

    if env.get::<bool>("ACCESS_DEV_BYPASS").unwrap_or(false) {
        if app_env == "local" && host == "127.0.0.1" {
            return Some(Mode::Bypass);
        }
        env.get::<LocalOnly>("ACCESS_DEV_BYPASS");
        return Some(Mode::Closed);
    }

    let allowed = env
        .get::<String>("ACCESS_ALLOWED_EMAILS")
        .map(|list| {
            list.split(',')
                .map(|email| email.trim().to_lowercase())
                .filter(|email| !email.is_empty())
                .collect()
        })
        .filter(|list: &Vec<String>| !list.is_empty())
        .unwrap_or_else(|| vec![OWNER.to_owned()]);
    let url: String = env.require("ACCESS_TEAM_DOMAIN");
    let url = env
        .get::<TeamUrl>("ACCESS_TEAM_DOMAIN")
        .map(|team| team.0)
        .filter(|_| !url.is_empty());
    let audience: String = env.require("ACCESS_AUD");

    match url {
        Some(url) if !audience.is_empty() => Some(Mode::Verify(Team { url, audience, allowed })),
        _ => Some(Mode::Closed),
    }
}

/// Always invalid: makes `ACCESS_DEV_BYPASS=true` a startup problem outside local development on 127.0.0.1.
struct LocalOnly;

impl FromStr for LocalOnly {
    type Err = &'static str;

    fn from_str(_: &str) -> Result<Self, Self::Err> {
        Err("it is only allowed with APP_ENV=local and SERVER_HOST=127.0.0.1")
    }
}

/// The team's address, `https://<host>` with no path; stored without a trailing slash.
struct TeamUrl(String);

impl FromStr for TeamUrl {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let host = value.strip_prefix("https://").map(|rest| rest.trim_end_matches('/'));
        match host {
            Some(host)
                if !host.is_empty()
                    && host
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) =>
            {
                Ok(Self(format!("https://{host}")))
            }
            _ => Err("it isn't the team's https:// address"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(vars: &[(&str, &str)]) -> (Mode, Result<(), String>) {
        let env = Env::from_iter(vars.iter().copied());
        let access = Access::from_env(&env);
        (access.mode, env.validate().map_err(|error| error.to_string()))
    }

    #[test]
    fn production_without_an_audience_refuses_to_start() {
        let (mode, result) = read(&[
            ("APP_ENV", "production"),
            ("ACCESS_TEAM_DOMAIN", "https://example-team.cloudflareaccess.com"),
        ]);

        assert!(result.unwrap_err().contains("ACCESS_AUD"));
        assert!(matches!(mode, Mode::Closed));
    }

    #[test]
    fn an_unset_environment_counts_as_production() {
        let (mode, result) = read(&[]);

        assert!(result.is_err(), "no Access settings and no APP_ENV started anyway");
        assert!(matches!(mode, Mode::Closed));
    }

    #[test]
    fn the_team_must_be_https() {
        for team in [
            "http://example-team.cloudflareaccess.com",
            "example-team.cloudflareaccess.com",
            "https://x.com/path",
        ] {
            let (_, result) = read(&[
                ("APP_ENV", "production"),
                ("ACCESS_TEAM_DOMAIN", team),
                ("ACCESS_AUD", "aud"),
            ]);
            assert!(result.is_err(), "{team} accepted");
        }
    }

    #[test]
    fn production_settings() {
        let (mode, result) = read(&[
            ("APP_ENV", "production"),
            ("ACCESS_TEAM_DOMAIN", "https://example-team.cloudflareaccess.com/"),
            ("ACCESS_AUD", "aud"),
            ("ACCESS_ALLOWED_EMAILS", "A@x.fr, b@y.fr"),
        ]);

        result.unwrap();
        let Mode::Verify(team) = mode else {
            panic!("mode = {mode:?}")
        };
        assert_eq!(team.url, "https://example-team.cloudflareaccess.com");
        assert_eq!(team.audience, "aud");
        assert_eq!(team.allowed, ["a@x.fr", "b@y.fr"]);
        assert!(!format!("{team:?}").contains("aud\""), "the AUD tag is printed");
    }

    #[test]
    fn only_the_owner_is_allowed_by_default() {
        let (mode, _) = read(&[
            ("ACCESS_TEAM_DOMAIN", "https://t.cloudflareaccess.com"),
            ("ACCESS_AUD", "aud"),
        ]);

        let Mode::Verify(team) = mode else {
            panic!("mode = {mode:?}")
        };
        assert_eq!(team.allowed, [OWNER]);
    }

    #[test]
    fn the_dev_bypass_needs_local_and_loopback() {
        for (app_env, host) in [
            ("production", "127.0.0.1"),
            ("testing", "127.0.0.1"),
            ("local", "0.0.0.0"),
            ("local", ""),
        ] {
            let (mode, result) = read(&[
                ("APP_ENV", app_env),
                ("SERVER_HOST", host),
                ("ACCESS_DEV_BYPASS", "true"),
            ]);
            assert!(result.is_err(), "bypass accepted for {app_env} on {host:?}");
            assert!(matches!(mode, Mode::Closed));
        }
    }

    #[test]
    fn the_dev_bypass_on_local_loopback() {
        let (mode, result) = read(&[
            ("APP_ENV", "local"),
            ("SERVER_HOST", "127.0.0.1"),
            ("ACCESS_DEV_BYPASS", "true"),
        ]);

        result.unwrap();
        assert!(matches!(mode, Mode::Bypass));
    }
}
