//! Checks that a request comes from the owner through Cloudflare Access: the `Cf-Access-Jwt-Assertion` token must be
//! signed (RS256) by one of the team's keys, for this application (`aud`), by the team (`iss`), still valid (`exp`,
//! `nbf`) and for an allowed email. Anything else is refused: the app fails closed.

use std::collections::HashMap;
use std::fmt;
use std::time::{Duration, Instant};

use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use laravel::http::client;
use laravel::time::ToSpan;
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::config::access::{Access, Mode, Team};

/// The token Cloudflare Access adds to every request it lets through.
pub const HEADER: &str = "cf-access-jwt-assertion";

/// The clock skew tolerated on `exp` and `nbf`, in seconds.
pub const LEEWAY: u64 = 30;

/// The team's certs are fetched again after this, even if every kid is known.
const KEYS_TTL: Duration = Duration::from_secs(3600);

/// Once a fetch missed the kid it was made for, unknown kids wait this long before the next fetch, so forged kids
/// can't flood the team's certs (a real rotation is found by the first fetch after a good one).
const REFETCH_EVERY: Duration = Duration::from_secs(30);

#[derive(Debug, thiserror::Error)]
pub enum Refusal {
    #[error("no token")]
    Missing,
    #[error("access is not configured")]
    NotConfigured,
    #[error("invalid token: {0}")]
    Invalid(String),
    #[error("unknown kid")]
    UnknownKey,
    #[error("team certs unavailable: {0}")]
    Certs(String),
    #[error("email not allowed")]
    Email,
}

/// Checks Access tokens against the team's certs, cached by kid.
pub struct Verifier {
    bypass: bool,
    team: Option<Team>,
    keys: Mutex<KeySet>,
}

#[derive(Default)]
struct KeySet {
    keys: HashMap<String, DecodingKey>,
    fetched: Option<Instant>,
    missed: bool,
}

#[derive(Deserialize)]
struct Claims {
    #[serde(default)]
    email: serde_json::Value,
}

impl fmt::Debug for Verifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Verifier")
            .field("bypass", &self.bypass)
            .field("team", &self.team)
            .finish_non_exhaustive()
    }
}

impl Verifier {
    pub fn new(access: &Access) -> Self {
        let team = match &access.mode {
            Mode::Verify(team) => Some(team.clone()),
            Mode::Bypass | Mode::Closed => None,
        };
        Self {
            bypass: matches!(access.mode, Mode::Bypass),
            team,
            keys: Mutex::new(KeySet::default()),
        }
    }

    /// Local development on 127.0.0.1 only: every request comes in.
    pub fn is_bypassed(&self) -> bool {
        self.bypass
    }

    /// The token's email when the token is valid for this application and the email is allowed.
    pub async fn verify(&self, token: &str) -> Result<String, Refusal> {
        if token.is_empty() {
            return Err(Refusal::Missing);
        }
        let Some(team) = self
            .team
            .as_ref()
            .filter(|team| !team.audience.is_empty() && !team.url.is_empty())
        else {
            return Err(Refusal::NotConfigured);
        };

        let header = decode_header(token).map_err(|error| Refusal::Invalid(error.to_string()))?;
        if header.alg != Algorithm::RS256 {
            return Err(Refusal::Invalid(format!("algorithm {:?}", header.alg)));
        }
        let kid = header
            .kid
            .filter(|kid| !kid.is_empty())
            .ok_or(Refusal::Invalid("no kid".into()))?;
        let key = self.key(team, &kid).await?;

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_audience(&[&team.audience]);
        validation.set_issuer(&[&team.url]);
        validation.set_required_spec_claims(&["exp", "aud", "iss"]);
        validation.validate_nbf = true;
        validation.leeway = LEEWAY;
        let claims = decode::<Claims>(token, &key, &validation)
            .map_err(|error| Refusal::Invalid(error.to_string()))?
            .claims;

        let email = claims.email.as_str().unwrap_or_default().to_lowercase();
        if email.is_empty() || !team.allowed.contains(&email) {
            return Err(Refusal::Email);
        }
        Ok(email)
    }

    async fn key(&self, team: &Team, kid: &str) -> Result<DecodingKey, Refusal> {
        let mut set = self.keys.lock().await;
        let known = set.keys.get(kid).cloned();
        let age = set.fetched.map(|at| at.elapsed());

        match (&known, age) {
            (Some(key), Some(age)) if age < KEYS_TTL => return Ok(key.clone()),
            (None, Some(age)) if set.missed && age < REFETCH_EVERY => return Err(Refusal::UnknownKey),
            _ => {}
        }

        set.fetched = Some(Instant::now());
        match fetch(&format!("{}/cdn-cgi/access/certs", team.url)).await {
            Ok(keys) => set.keys = keys,
            Err(error) => {
                set.missed = true;
                // Cloudflare unreachable: a key it served before stays good until it answers again...
                return known.ok_or(error);
            }
        }
        let key = set.keys.get(kid).cloned();
        set.missed = key.is_none();
        key.ok_or(Refusal::UnknownKey)
    }
}

#[derive(Deserialize)]
struct Jwks {
    keys: Vec<Jwk>,
}

#[derive(Deserialize)]
struct Jwk {
    #[serde(default)]
    kid: String,
    #[serde(default)]
    kty: String,
    #[serde(default)]
    n: String,
    #[serde(default)]
    e: String,
}

async fn fetch(url: &str) -> Result<HashMap<String, DecodingKey>, Refusal> {
    let response = client::get(url)
        .timeout(5.seconds())
        .await
        .map_err(|error| Refusal::Certs(error.to_string()))?;
    if !response.successful() {
        return Err(Refusal::Certs(format!("status {}", response.status())));
    }
    let jwks: Jwks = response.json().map_err(|error| Refusal::Certs(error.to_string()))?;

    let keys: HashMap<_, _> = jwks
        .keys
        .into_iter()
        // at least 2048-bit moduli (342 base64url characters)...
        .filter(|jwk| jwk.kty == "RSA" && !jwk.kid.is_empty() && jwk.n.trim_end_matches('=').len() >= 342)
        .filter_map(|jwk| Some((jwk.kid, DecodingKey::from_rsa_components(&jwk.n, &jwk.e).ok()?)))
        .collect();
    if keys.is_empty() {
        return Err(Refusal::Certs("no RSA key".into()));
    }
    Ok(keys)
}
