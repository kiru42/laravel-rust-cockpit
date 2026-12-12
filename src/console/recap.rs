//! `notify:recap`: « Récap du soir » to every subscribed browser, at 21:00 in Paris.

use laravel::config::Section;
use laravel::console::{Console, command};

use crate::brain::{self, Push};
use crate::config::brain::Brain;
use crate::config::services;
use crate::models::PushSubscription;
use crate::push::{self, Subscription};

/// Some sends failed: how many went, and the first failure.
#[derive(Debug)]
pub struct Partial {
    pub sent: usize,
    pub error: String,
}

/// Sends one push to every subscription; a subscription the push service says is gone is removed.
pub async fn send_all(push: &Push) -> Result<usize, Partial> {
    let fail = |error: String| Partial { sent: 0, error };
    let settings = laravel::config().section::<services::Push>().clone();
    let file = settings.keys_file.clone();
    let keys = tokio::task::spawn_blocking(move || push::load_keys(&file))
        .await
        .map_err(|error| fail(error.to_string()))?
        .map_err(|error| fail(error.to_string()))?;
    let subscriptions = PushSubscription::query()
        .get()
        .await
        .map_err(|error| fail(error.to_string()))?;
    let mut partial = Partial {
        sent: 0,
        error: String::new(),
    };
    for row in subscriptions {
        let subscription = Subscription {
            endpoint: row.endpoint.clone(),
            p256dh: row.p256dh.clone(),
            auth: row.auth.clone(),
        };
        match push::send(&keys, &settings.subject, &subscription, push).await {
            Ok(()) => partial.sent += 1,
            Err(push::Error::Gone) => {
                tracing::info!(id = row.id, "push subscription gone, removed");
                let _ = row.delete().await;
            }
            Err(error) => {
                tracing::warn!(id = row.id, %error, "push failed");
                if partial.error.is_empty() {
                    partial.error = error.to_string();
                }
            }
        }
    }
    if partial.error.is_empty() {
        Ok(partial.sent)
    } else {
        Err(partial)
    }
}

/// Today's recap, sent; nothing to say, or nobody subscribed: nothing sent.
pub async fn send_recap(brain: &Brain) -> laravel::Result<usize> {
    if PushSubscription::query().count().await? == 0 {
        return Ok(0);
    }
    let today = brain::today(laravel::now().timestamp());
    let brain = brain.open();
    let Some(push) = tokio::task::spawn_blocking(move || brain.recap(today)).await?? else {
        return Ok(0);
    };
    match send_all(&push).await {
        Ok(sent) => Ok(sent),
        Err(partial) if partial.sent > 0 => Ok(partial.sent),
        Err(partial) => Err(laravel::Error::msg(partial.error)),
    }
}

/// Send the evening recap push
#[command("notify:recap")]
async fn notify_recap(console: &mut Console, brain: Section<Brain>) -> laravel::Result<()> {
    let sent = send_recap(&brain).await?;
    console.line(format!("recap sent to {sent} subscription(s)"));
    Ok(())
}

/// Whether it is `hour`:00 in Paris: the scheduler counts in UTC, the recap follows Paris time.
pub fn at_paris(hour: i8) -> bool {
    laravel::now().in_tz("Europe/Paris").is_ok_and(|now| now.hour() == hour)
}
