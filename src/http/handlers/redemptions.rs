//! « Échanger »: buy a reward with points.

use laravel::config::Section;
use laravel::prelude::*;

use crate::brain;
use crate::config::brain::Brain;
use crate::http::handlers::writes;

#[laravel::input]
#[validate(anyone)]
pub struct StoreRedemption {
    #[validate(required, max_length(512))]
    file: String,
    #[serde(default)]
    n: usize,
    #[validate(required, max_length(400))]
    item: String,
}

/// Ticks the reward and logs its price in the Points Log, one commit, with « Annuler ».
pub async fn store(brain: Section<Brain>, Valid(form): Valid<StoreRedemption>) -> laravel::Result<Redirect> {
    let today = brain::today(laravel::now().timestamp());
    let outcome = writes::run(&brain, move |brain| {
        Ok(brain.redeem(&form.file, form.n, &form.item, today))
    })
    .await??;
    let message = match &outcome {
        Ok(redemption) => format!("Échangé : {} (-{} pts)", redemption.text, redemption.price),
        Err(_) => String::new(),
    };
    writes::done(outcome.map(|redemption| redemption.commit), &message)
}
