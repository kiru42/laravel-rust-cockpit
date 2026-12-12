use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;

use crate::brain::Push;
use crate::console::recap;
use crate::http::handlers::writes::Toast;
use crate::models::{PushSubscription, endpoint_hash};

fn toast(message: &str, error: bool) -> laravel::Result<Redirect> {
    let toast = if error {
        Toast {
            error: message.to_owned(),
            ..Toast::default()
        }
    } else {
        Toast {
            message: message.to_owned(),
            ..Toast::default()
        }
    };
    inertia::flash("toast", toast)?;
    Ok(Redirect::back())
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreSubscription {
    #[validate(required, max_length(2048), starts_with("https://"))]
    endpoint: String,
    #[validate(required, max_length(200))]
    p256dh: String,
    #[validate(required, max_length(100))]
    auth: String,
}

/// Turns notifications on for this browser (its subscription replaces an older one of the same endpoint).
pub async fn store(Valid(form): Valid<StoreSubscription>) -> laravel::Result<Redirect> {
    let hash = endpoint_hash(&form.endpoint);
    PushSubscription::query()
        .filter(PushSubscription::endpoint_hash.eq(&hash))
        .delete()
        .await?;
    create!(PushSubscription {
        endpoint: form.endpoint,
        endpoint_hash: hash,
        p256dh: form.p256dh,
        auth: form.auth,
    })
    .await?;
    toast("Notifications activées sur cet appareil.", false)
}

#[laravel::input]
#[validate(anyone)]
pub struct DestroySubscription {
    #[validate(required, max_length(2048))]
    endpoint: String,
}

/// Turns them off for this browser.
pub async fn destroy(Valid(form): Valid<DestroySubscription>) -> laravel::Result<Redirect> {
    PushSubscription::query()
        .filter(PushSubscription::endpoint_hash.eq(endpoint_hash(&form.endpoint)))
        .delete()
        .await?;
    toast("Notifications désactivées sur cet appareil.", false)
}

/// Sends a test push to every subscribed device, on a click only.
pub async fn test() -> laravel::Result<Redirect> {
    let push = Push {
        title: "Cockpit Rust".into(),
        body: "Notification de test.".into(),
        url: "/settings".into(),
        tag: "test".into(),
    };
    match recap::send_all(&push).await {
        Ok(_) | Err(recap::Partial { sent: 1.., .. }) => toast("Notification de test envoyée.", false),
        Err(_) => toast("La notification de test n'est pas partie.", true),
    }
}
