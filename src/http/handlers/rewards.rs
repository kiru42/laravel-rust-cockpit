use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::brain;
use crate::config::brain::Brain;

/// « Récompenses »: the balance, Karma, the reward lists' items with their price, the Karma tiers.
pub async fn index(brain: Section<Brain>) -> laravel::Result<Page> {
    let today = brain::today(laravel::now().timestamp());
    let brain = brain.open();
    let (wallet, all) =
        tokio::task::spawn_blocking(move || Ok::<_, brain::Error>((brain.wallet(today)?, brain.lists()?))).await??;
    let (mut lists, mut tiers) = (Vec::new(), Vec::new());
    for mut list in all.into_iter().filter(|list| list.rewards) {
        let mut items = Vec::new();
        for item in std::mem::take(&mut list.items) {
            if let Some(karma) = item.karma {
                tiers.push(json!({
                    "text": item.text,
                    "karma": karma,
                    "horizon": item.horizon,
                    "list": list.name,
                    "unlocked": item.done,
                }));
            } else if !item.done {
                items.push(item);
            }
        }
        if !items.is_empty() {
            list.items = items;
            lists.push(list);
        }
    }
    Ok(inertia::render("Rewards/Index", props! { wallet, lists, tiers }))
}
