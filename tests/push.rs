mod support;

use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;
use support::{SignedIn, Team};

// a real P-256 public key and auth secret, as a browser's PushManager gives them (RFC 8291 test vector)
const P256DH: &str = "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
const ENDPOINT: &str = "https://push.example.com/abc";

fn monday(app: &Application) {
    let nine: Timestamp = "2026-12-07T09:00:00Z".parse().unwrap();
    app.travel_to(nine);
}

fn subscribe(app: &Application, team: &Team) -> laravel::testing::TestRequest {
    app.post("/push/subscriptions")
        .signed_in(team)
        .from("/settings")
        .follow_redirects()
        .form([("endpoint", ENDPOINT), ("p256dh", P256DH), ("auth", AUTH)])
}

#[laravel::test]
async fn notifications_are_turned_on_and_off_from_the_settings(app: Application) {
    let team = Team::new();
    app.get("/settings")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("subscriptions", 0)
        .equals("calendar", "");

    subscribe(&app, &team)
        .await
        .assert_inertia()
        .flash("toast.message", "Notifications activées sur cet appareil.")
        .equals("subscriptions", 1);
    subscribe(&app, &team).await.assert_inertia().equals("subscriptions", 1);

    app.delete("/push/subscriptions")
        .signed_in(&team)
        .from("/settings")
        .json(json!({ "endpoint": ENDPOINT }))
        .await
        .assert_redirect();
    app.get("/settings")
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("subscriptions", 0);
}

#[laravel::test]
async fn the_evening_recap_goes_to_every_subscribed_browser(app: Application) {
    let team = Team::new();
    let at: Timestamp = "2026-12-07T20:00:00Z".parse().unwrap(); // 21:00 in Paris
    app.travel_to(at);
    subscribe(&app, &team).await.assert_ok();
    let http = client::fake().with("push.example.com/*", 201);

    app.command("notify:recap")
        .await
        .assert_successful()
        .assert_output_contains("recap sent to 1 subscription(s)");
    http.assert_sent(|request| {
        request.url().starts_with(ENDPOINT)
            && request
                .header("authorization")
                .is_some_and(|value| value.starts_with("vapid t="))
            && request.header("content-encoding") == Some("aes128gcm")
    });
    assert!(
        app::console::recap::at_paris(21),
        "20:00 UTC in December is 21:00 in Paris"
    );
    drop(http);

    let _gone = client::fake().with("push.example.com/*", 410);
    app.command("notify:recap").await.assert_successful();
    app.get("/settings")
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("subscriptions", 0);
}

fn with_agenda() -> Application {
    app::testing::configure().with_env("CALENDAR", "fixed").create()
}

#[laravel::test]
async fn without_an_agenda_the_load_has_no_busy_time(app: Application) {
    let team = Team::new();
    monday(&app);
    app.get("/today")
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("load.busy", 0);
}

#[laravel::test(app = with_agenda)]
async fn the_agenda_counts_in_the_load_when_one_is_plugged_in(app: Application) {
    let team = Team::new();
    monday(&app);
    app.get("/today")
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("load.busy", 60)
        .equals(
            "load.phrase",
            "1h prévues · 30 min en retard · 1h d'agenda · 6h libres · reste 3h30",
        );
}
