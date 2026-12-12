use laravel::config::Section;
use laravel::cookie::Cookie;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::ToSpan;

use crate::config::services::{Calendar, Push};
use crate::models::PushSubscription;

/// « Réglages »: notifications (this instance's own keys) and whether an agenda is plugged in.
pub async fn index(push: Section<Push>, calendar: Section<Calendar>) -> laravel::Result<Page> {
    let file = push.keys_file.clone();
    let keys = tokio::task::spawn_blocking(move || crate::push::load_keys(&file)).await??;
    let subscriptions = PushSubscription::query().count().await?;
    let calendar = calendar.source.as_ref().map_or("", |source| source.name());
    Ok(inertia::render(
        "Settings/Index",
        props! {
            "vapidKey" => keys.public,
            subscriptions,
            calendar,
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateLanguage {
    #[validate(required, one_of("fr", "en"))]
    lang: String,
}

/// Keeps the language for a year in a cookie; the page reloads in it.
pub async fn language(Valid(form): Valid<UpdateLanguage>) -> Redirect {
    Redirect::to("/settings").with_cookie(Cookie::new("lang", form.lang).max_age(365.days()))
}
