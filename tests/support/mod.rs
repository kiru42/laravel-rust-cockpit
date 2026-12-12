//! A fake Cloudflare Access team for tests: it serves its certs through the HTTP client fake and signs tokens with
//! RSA keys generated when the tests run (nothing is committed, nothing else trusts them).
#![allow(dead_code)]

pub mod brain;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use laravel::http::client::{self, HttpFake};
use laravel::testing::TestRequest;
use rsa::PrivateKey;
use rsa::pkcs1::EncodeRsaPrivateKey;
use rsa::traits::PublicKeyParts;
use serde_json::{Value, json};

pub const TEAM_URL: &str = "https://example-test.cloudflareaccess.com";
pub const AUDIENCE: &str = "test-audience";
pub const EMAIL: &str = "owner@example.com";
pub const HEADER: &str = "cf-access-jwt-assertion";

/// A test-only RSA key: the private key (PKCS#1 DER) and its public JWK.
struct TestKey {
    der: Vec<u8>,
    jwk: Value,
}

/// The keys `team-1`, `team-2` and `stranger`, each generated once per test binary on first use.
fn key(kid: &str) -> &'static TestKey {
    static KEYS: [OnceLock<TestKey>; 3] = [const { OnceLock::new() }; 3];
    let (slot, kid) = match kid {
        "team-1" => (0, "team-1"),
        "team-2" => (1, "team-2"),
        _ => (2, "stranger"),
    };
    KEYS[slot].get_or_init(|| {
        let private = PrivateKey::new(&mut getrandom::SysRng, 2048).unwrap();
        TestKey {
            der: private.to_pkcs1_der().unwrap().as_bytes().to_vec(),
            jwk: json!({
                "kid": kid,
                "kty": "RSA",
                "alg": "RS256",
                "use": "sig",
                "n": URL_SAFE_NO_PAD.encode(private.n_bytes()),
                "e": URL_SAFE_NO_PAD.encode(private.e_bytes()),
            }),
        }
    })
}

/// The team at `TEAM_URL`: `GET /cdn-cgi/access/certs` answers its public keys. Keep it alive during the test.
pub struct Team {
    _fake: HttpFake,
    current: Mutex<&'static str>,
    served: Arc<Mutex<Vec<&'static str>>>,
    fetches: Arc<AtomicUsize>,
}

impl Team {
    pub fn new() -> Self {
        let served = Arc::new(Mutex::new(vec!["team-1"]));
        let fetches = Arc::new(AtomicUsize::new(0));

        let (serving, counting) = (Arc::clone(&served), Arc::clone(&fetches));
        let fake = client::fake().with(
            "example-test.cloudflareaccess.com/cdn-cgi/access/certs",
            move |_: &client::Request| {
                counting.fetch_add(1, Ordering::SeqCst);
                let keys: Vec<Value> = serving.lock().unwrap().iter().map(|kid| key(kid).jwk.clone()).collect();
                json!({ "keys": keys })
            },
        );

        Self {
            _fake: fake,
            current: Mutex::new("team-1"),
            served,
            fetches,
        }
    }

    /// How many times the team's certs were fetched.
    pub fn fetches(&self) -> usize {
        self.fetches.load(Ordering::SeqCst)
    }

    /// Signs with a new key from now on and serves it next to the old one, as Cloudflare does.
    pub fn rotate(&self) {
        *self.current.lock().unwrap() = "team-2";
        self.served.lock().unwrap().push("team-2");
    }

    /// The claims of a valid Access token for the owner, valid for an hour.
    pub fn claims(&self) -> Value {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        json!({
            "aud": [AUDIENCE],
            "iss": TEAM_URL,
            "email": EMAIL,
            "sub": "user-id",
            "iat": now,
            "nbf": now,
            "exp": now + 3600,
            "type": "app",
        })
    }

    /// A valid token of the team for the owner.
    pub fn valid_token(&self) -> String {
        self.token(&self.claims())
    }

    /// Signs claims with the team's current key.
    pub fn token(&self, claims: &Value) -> String {
        let kid = *self.current.lock().unwrap();
        sign(kid, kid, claims)
    }

    /// Signs claims with a key the team never served.
    pub fn token_signed_by_stranger(&self, claims: &Value) -> String {
        sign("stranger", "stranger", claims)
    }

    /// Signs claims with HMAC, using the team key's public modulus as the secret (the classic alg confusion).
    pub fn token_hs256(&self, claims: &Value) -> String {
        let modulus = URL_SAFE_NO_PAD
            .decode(key("team-1").jwk["n"].as_str().unwrap())
            .unwrap();
        let mut header = Header::new(Algorithm::HS256);
        header.kid = Some("team-1".into());
        encode(&header, claims, &EncodingKey::from_secret(&modulus).unwrap()).unwrap()
    }

    /// An unsigned token (`alg: none`).
    pub fn token_none(&self, claims: &Value) -> String {
        let header = URL_SAFE_NO_PAD.encode(json!({ "alg": "none", "typ": "JWT", "kid": "team-1" }).to_string());
        let payload = URL_SAFE_NO_PAD.encode(claims.to_string());
        format!("{header}.{payload}.")
    }
}

fn sign(kid: &str, key: &str, claims: &Value) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(kid.to_owned());
    encode(&header, claims, &EncodingKey::from_rsa_der(&self::key(key).der)).unwrap()
}

/// Sends the request as the owner through Cloudflare Access.
pub trait SignedIn {
    fn signed_in(self, team: &Team) -> Self;
}

impl SignedIn for TestRequest {
    fn signed_in(self, team: &Team) -> Self {
        self.header(HEADER, team.valid_token())
    }
}
