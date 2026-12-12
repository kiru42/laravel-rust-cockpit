mod support;

use std::time::{SystemTime, UNIX_EPOCH};

use app::access::Verifier;
use app::config::access::{Access, Mode, Team as Settings};
use laravel::testing::prelude::*;
use serde_json::Value;
use support::{AUDIENCE, EMAIL, HEADER, SignedIn, TEAM_URL, Team};

fn verifier() -> Verifier {
    Verifier::new(&Access {
        mode: Mode::Verify(Settings {
            url: TEAM_URL.into(),
            audience: AUDIENCE.into(),
            allowed: vec![EMAIL.into()],
        }),
    })
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64
}

fn changed(team: &Team, change: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Value {
    let mut claims = team.claims();
    change(claims.as_object_mut().unwrap());
    claims
}

fn in_production() -> Application {
    app::testing::without_database()
        .with_env("APP_ENV", "production")
        .with_env("APP_DEBUG", "false")
        .with_env("APP_URL", "https://cockpit-rust.example.com")
        .create()
}

// The token check itself...

#[laravel::test]
async fn a_valid_token_of_the_team_passes(_app: Application) {
    let team = Team::new();

    assert_eq!(verifier().verify(&team.valid_token()).await.unwrap(), EMAIL);
}

#[laravel::test]
async fn the_email_is_compared_without_case(_app: Application) {
    let team = Team::new();
    let claims = changed(&team, |c| {
        c.insert("email".into(), "Owner@Example.com".into());
    });

    verifier().verify(&team.token(&claims)).await.unwrap();
}

#[laravel::test]
async fn bad_tokens_are_refused(_app: Application) {
    let team = Team::new();
    let verifier = verifier();
    let cases: Vec<(&str, Value)> = vec![
        (
            "wrong audience",
            changed(&team, |c| drop(c.insert("aud".into(), json!(["another-app"])))),
        ),
        ("no audience", changed(&team, |c| drop(c.remove("aud")))),
        (
            "wrong issuer",
            changed(&team, |c| {
                drop(c.insert("iss".into(), "https://evil.cloudflareaccess.com".into()))
            }),
        ),
        ("no issuer", changed(&team, |c| drop(c.remove("iss")))),
        (
            "expired",
            changed(&team, |c| drop(c.insert("exp".into(), (now() - 120).into()))),
        ),
        ("no expiry", changed(&team, |c| drop(c.remove("exp")))),
        (
            "not yet valid",
            changed(&team, |c| drop(c.insert("nbf".into(), (now() + 300).into()))),
        ),
        (
            "another email",
            changed(&team, |c| drop(c.insert("email".into(), "someone@example.com".into()))),
        ),
        ("no email", changed(&team, |c| drop(c.remove("email")))),
        (
            "email of wrong type",
            changed(&team, |c| drop(c.insert("email".into(), 42.into()))),
        ),
    ];

    for (name, claims) in cases {
        assert!(
            verifier.verify(&team.token(&claims)).await.is_err(),
            "{name}: bad token accepted"
        );
    }
}

#[laravel::test]
async fn a_small_clock_skew_is_tolerated(_app: Application) {
    let team = Team::new();
    let claims = changed(&team, |c| drop(c.insert("exp".into(), (now() - 10).into())));

    verifier().verify(&team.token(&claims)).await.unwrap();
}

#[laravel::test]
async fn forged_tokens_are_refused(_app: Application) {
    let team = Team::new();
    let verifier = verifier();
    let claims = team.claims();

    for (name, token) in [
        ("missing", String::new()),
        ("garbage", "not-a-jwt".to_owned()),
        ("unknown key", team.token_signed_by_stranger(&claims)),
        ("HMAC with the public key", team.token_hs256(&claims)),
        ("alg none", team.token_none(&claims)),
    ] {
        assert!(verifier.verify(&token).await.is_err(), "{name}: forged token accepted");
    }
}

#[laravel::test]
async fn without_settings_every_token_is_refused(_app: Application) {
    let team = Team::new();
    let closed = Verifier::new(&Access { mode: Mode::Closed });

    assert!(closed.verify(&team.valid_token()).await.is_err());
    assert!(!closed.is_bypassed());
}

#[laravel::test]
async fn a_new_key_of_the_team_is_fetched_on_first_sight(_app: Application) {
    let team = Team::new();
    let verifier = verifier();
    verifier.verify(&team.valid_token()).await.unwrap();

    team.rotate();

    verifier
        .verify(&team.valid_token())
        .await
        .expect("token signed with the rotated key refused");
    assert_eq!(team.fetches(), 2);
}

#[laravel::test]
async fn unknown_keys_do_not_hammer_the_teams_certs(_app: Application) {
    let team = Team::new();
    let verifier = verifier();

    for _ in 0..5 {
        let _ = verifier.verify(&team.token_signed_by_stranger(&team.claims())).await;
    }

    assert!(
        team.fetches() <= 2,
        "certs fetched {} times for 5 unknown keys",
        team.fetches()
    );
}

#[laravel::test]
async fn the_certs_are_cached(_app: Application) {
    let team = Team::new();
    let verifier = verifier();

    for _ in 0..3 {
        verifier.verify(&team.valid_token()).await.unwrap();
    }

    assert_eq!(team.fetches(), 1);
}

// Every request...

#[laravel::test]
async fn a_request_without_access_token_is_refused(app: Application) {
    let _team = Team::new();

    for path in [
        "/",
        "/folders",
        "/notes?path=projects/alpha/About.md",
        "/api/version",
        "/favicon.ico",
        "/nothing-here",
    ] {
        app.get(path).await.assert_forbidden().assert_dont_see("Alpha");
    }
}

#[laravel::test]
async fn a_forged_or_foreign_token_is_refused(app: Application) {
    let team = Team::new();
    let claims = team.claims();

    for (name, token) in [
        ("garbage", "forged".to_owned()),
        ("stranger key", team.token_signed_by_stranger(&claims)),
        ("alg none", team.token_none(&claims)),
        ("HMAC", team.token_hs256(&claims)),
        (
            "expired",
            team.token(&changed(&team, |c| drop(c.insert("exp".into(), (now() - 3600).into())))),
        ),
        (
            "another email",
            team.token(&changed(&team, |c| {
                drop(c.insert("email".into(), "x@example.com".into()))
            })),
        ),
        (
            "wrong aud",
            team.token(&changed(&team, |c| drop(c.insert("aud".into(), json!(["other-app"]))))),
        ),
    ] {
        let response = app.get("/").header(HEADER, token).await;
        assert_eq!(response.status(), 403, "{name}");
    }
}

#[laravel::test]
async fn a_valid_token_of_the_team_opens_the_cockpit(app: Application) {
    let team = Team::new();

    app.get("/")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Todos/Index");
}

#[laravel::test]
async fn healthz_answers_without_token(app: Application) {
    let response = app.get("/healthz").await;

    response.assert_ok();
    let body = response.json();
    assert_eq!(body["status"], "ok");
    assert!(
        !body["version"].as_str().unwrap_or_default().is_empty(),
        "healthz = {body}"
    );
    app.request(laravel::http::Method::HEAD, "/healthz").await.assert_ok();
}

#[laravel::test]
async fn only_reading_healthz_skips_the_token(app: Application) {
    let _team = Team::new();

    app.post("/healthz").await.assert_forbidden();
    app.get("/up").await.assert_forbidden();
}

#[laravel::test]
async fn every_answer_carries_the_security_headers(app: Application) {
    let team = Team::new();
    let responses = [
        ("page", app.get("/").signed_in(&team).await),
        ("refusal", app.get("/").await),
        ("healthz", app.get("/healthz").await),
        ("404", app.get("/nothing-here").signed_in(&team).await),
    ];

    for (name, response) in responses {
        let csp = response.header("content-security-policy").unwrap_or_default();
        for part in [
            "default-src 'self'",
            "script-src 'self'",
            "frame-ancestors 'none'",
            "object-src 'none'",
            "base-uri 'none'",
        ] {
            assert!(csp.contains(part), "{name}: CSP {csp:?} misses {part:?}");
        }
        assert!(
            !csp.contains("unsafe-inline") && !csp.contains("unsafe-eval"),
            "{name}: unsafe CSP {csp:?}"
        );
        response
            .assert_header("x-content-type-options", "nosniff")
            .assert_header("x-frame-options", "DENY")
            .assert_header("referrer-policy", "same-origin")
            .assert_header("cross-origin-opener-policy", "same-origin")
            .assert_header_contains("strict-transport-security", "max-age=")
            .assert_header_contains("permissions-policy", "camera=()");
    }
}

#[laravel::test]
async fn the_home_page_loads_no_third_party_resource(app: Application) {
    let team = Team::new();

    app.get("/")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_dont_see("https://")
        .assert_dont_see_html("<script>");
}

#[laravel::test]
async fn a_write_from_another_site_is_refused(app: Application) {
    let team = Team::new();

    app.post("/")
        .signed_in(&team)
        .header("sec-fetch-site", "cross-site")
        .await
        .assert_forbidden();
    app.post("/")
        .signed_in(&team)
        .header("sec-fetch-site", "same-site")
        .await
        .assert_forbidden();
    app.post("/")
        .signed_in(&team)
        .header("origin", "https://evil.example")
        .await
        .assert_forbidden();
}

#[laravel::test(app = in_production)]
async fn only_the_cockpit_hosts_are_served(app: Application) {
    let team = Team::new();

    app.get("/")
        .signed_in(&team)
        .header("host", "evil.example")
        .await
        .assert_bad_request();
    app.get("/")
        .signed_in(&team)
        .header("host", "cockpit-rust.example.com")
        .await
        .assert_ok();
    app.get("/healthz").header("host", "127.0.0.1:4391").await.assert_ok();
}
