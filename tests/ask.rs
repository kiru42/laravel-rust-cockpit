mod support;

use laravel::http::client;
use laravel::testing::prelude::*;
use support::brain::{Copy, writable};
use support::{SignedIn, Team};

fn asking() -> Application {
    app::testing::configure()
        .with_env("ASK_ENGINE", "fake")
        .with_env("ASK_FAKE_TEXT", "Les petites habitudes se cumulent [1].")
        .create()
}

fn asking_twice_an_hour() -> Application {
    app::testing::configure()
        .with_env("ASK_ENGINE", "fake")
        .with_env("ASK_PER_HOUR", "2")
        .create()
}

fn asking_without_budget() -> Application {
    app::testing::configure()
        .with_env("ASK_ENGINE", "fake")
        .with_env("ASK_CAP_CENTS", "0")
        .create()
}

fn ask(app: &Application, team: &Team, question: &str) -> laravel::testing::TestRequest {
    app.post("/ask")
        .signed_in(team)
        .from("/ask")
        .follow_redirects()
        .form([("question", question)])
}

#[laravel::test(app = asking)]
async fn a_question_gets_an_answer_citing_its_notes(app: Application) {
    let team = Team::new();
    app.get("/ask")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Ask/Index")
        .equals("configured", true);

    ask(&app, &team, "what about habits?")
        .await
        .assert_inertia()
        .flash("answer.answer.text", "Les petites habitudes se cumulent [1].")
        .flash(
            "answer.answer.sources.0.path",
            "resources/reference/Books/Book - Atomic Habits.md",
        )
        .equals("spentUsd", 0.001);
}

#[laravel::test(app = asking_twice_an_hour)]
async fn asking_is_refused_past_the_hourly_limit(app: Application) {
    let team = Team::new();
    ask(&app, &team, "habits").await.assert_ok();
    ask(&app, &team, "habits").await.assert_ok();
    ask(&app, &team, "habits")
        .await
        .assert_inertia()
        .flash(
            "toast.error",
            "Tu as déjà posé 2 questions dans l'heure : réessaie un peu plus tard.",
        )
        .missing_flash("answer");
}

#[laravel::test(app = asking_without_budget)]
async fn asking_is_refused_past_the_monthly_cap(app: Application) {
    let team = Team::new();
    ask(&app, &team, "habits").await.assert_inertia().flash(
        "toast.error",
        "Plafond du mois atteint : plus de question payante avant le mois prochain.",
    );
}

#[laravel::test(app = writable)]
async fn without_an_engine_asking_says_it_is_not_set_up_and_never_writes(app: Application) {
    let team = Team::new();
    let copy = Copy::current();
    app.get("/ask")
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("configured", false);
    ask(&app, &team, "habits")
        .await
        .assert_inertia()
        .flash("toast.error", "Demander au brain n'est pas branché sur cette instance.");
    assert_eq!(copy.commits(), "1");
}

#[laravel::test]
async fn claude_sends_the_key_from_its_file_and_counts_the_cost(_app: Application) {
    let dir = std::env::temp_dir().join(format!("cockpit-rust-key-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let key = dir.join("key");
    std::fs::write(&key, "sk-test\n").unwrap();
    let http = client::fake().with(
        "api.anthropic.com/v1/messages",
        serde_json::json!({
            "content": [{ "type": "text", "text": "ok [1]" }],
            "usage": { "input_tokens": 1_000_000, "output_tokens": 0 },
        }),
    );

    let claude = app::ask::Claude {
        key_file: key.to_string_lossy().into_owned(),
        model: String::new(),
        base_url: String::new(),
    };
    let reply = claude.complete("s", "u").await.unwrap();
    assert_eq!((reply.text.as_str(), reply.cost_usd), ("ok [1]", 1.0));
    http.assert_sent(|request| request.header("x-api-key") == Some("sk-test"));

    let missing = app::ask::Claude {
        key_file: "/nope".into(),
        model: String::new(),
        base_url: String::new(),
    };
    assert!(matches!(
        missing.complete("s", "u").await,
        Err(app::ask::Error::NotConfigured)
    ));
    std::fs::remove_dir_all(dir).unwrap();
}
