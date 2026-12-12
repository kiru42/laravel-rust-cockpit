//! « Demander au brain »: a question, an answer from the brain's notes, each source cited. Read only.

use laravel::cache;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::ToSpan;
use serde_json::json;

use crate::ask;
use crate::config::ask::Ask;
use crate::config::brain::Brain;
use crate::http::handlers::writes::Toast;

/// The month's paid spend in micro-dollars, in the cache (database store in production).
fn spent_key() -> String {
    format!("ask:spend:{}", laravel::now().strftime("%Y-%m"))
}

async fn spent() -> laravel::Result<f64> {
    let micro: Option<i64> = cache::get(&spent_key()).await?;
    Ok(micro.unwrap_or(0) as f64 / 1e6)
}

/// Takes one call from the hourly limit and checks the month's cap: the plain reason of a refusal (None when the call
/// may go). Shared by every use of the engine.
pub async fn budget(settings: &Ask) -> laravel::Result<Option<String>> {
    if rate_limit::attempt("ask", Limit::per_hour(settings.per_hour))
        .await?
        .is_err()
    {
        return Ok(Some(format!(
            "Tu as déjà posé {} questions dans l'heure : réessaie un peu plus tard.",
            settings.per_hour
        )));
    }
    if spent().await? >= settings.cap_usd() {
        return Ok(Some(
            "Plafond du mois atteint : plus de question payante avant le mois prochain.".to_owned(),
        ));
    }
    Ok(None)
}

/// Adds an engine call's cost to the month's spend.
pub async fn spend(cost_usd: f64) -> laravel::Result<()> {
    if cost_usd > 0.0 {
        cache::increment_or_add(&spent_key(), (cost_usd * 1e6 + 0.5) as i64, 40.days()).await?;
    }
    Ok(())
}

/// The question box, whether an engine is set up, and the month's spend against the cap.
pub async fn index(settings: Section<Ask>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Ask/Index",
        props! {
            configured => settings.engine.is_some(),
            "capUsd" => settings.cap_usd(),
            "spentUsd" => spent().await?,
            "perHour" => settings.per_hour,
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreQuestion {
    #[validate(required, min_length(3), max_length(500))]
    question: String,
}

fn refuse(message: &str) -> laravel::Result<Redirect> {
    inertia::flash(
        "toast",
        Toast {
            error: message.to_owned(),
            ..Toast::default()
        },
    )?;
    Ok(Redirect::back())
}

/// Asks the brain. Past the hourly limit or the month's cap it refuses with a plain reason; it never writes.
pub async fn store(
    settings: Section<Ask>,
    brain: Section<Brain>,
    Valid(form): Valid<StoreQuestion>,
) -> laravel::Result<Redirect> {
    const NOT_SET_UP: &str = "Demander au brain n'est pas branché sur cette instance.";
    let Some(engine) = settings.engine() else {
        return refuse(NOT_SET_UP);
    };
    if let Some(reason) = budget(&settings).await? {
        return refuse(&reason);
    }
    let brain = brain.open();
    let library = tokio::task::spawn_blocking(move || brain.library()).await??;
    let answer = match ask::ask(Some(&engine), &library, &form.question).await {
        Ok(answer) => answer,
        Err(ask::Error::NotConfigured) => return refuse(NOT_SET_UP),
        Err(error) => {
            tracing::warn!(engine = engine.name(), %error, "ask failed");
            return refuse("Aucun moteur n'a pu répondre. Réessaie dans un moment.");
        }
    };
    spend(answer.cost_usd).await?;
    inertia::flash("answer", json!({ "question": form.question, "answer": answer }))?;
    Ok(Redirect::back())
}
