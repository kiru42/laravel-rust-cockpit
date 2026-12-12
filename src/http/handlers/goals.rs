use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::brain::{self, Goal};
use crate::config::brain::Brain;

#[derive(Serialize)]
struct Pillar {
    name: String,
    goals: Vec<Goal>,
}

/// « Objectifs »: each pillar's goals with their progress and whether they are behind their plan.
pub async fn index(brain: Section<Brain>) -> laravel::Result<Page> {
    let today = brain::today(laravel::now().timestamp());
    let brain = brain.open();
    let goals = tokio::task::spawn_blocking(move || brain.goals(today)).await??;
    let mut pillars: Vec<Pillar> = Vec::new();
    for goal in goals {
        match pillars.last_mut() {
            Some(pillar) if pillar.name == goal.pillar => pillar.goals.push(goal),
            _ => pillars.push(Pillar {
                name: goal.pillar.clone(),
                goals: vec![goal],
            }),
        }
    }
    Ok(inertia::render(
        "Goals/Index",
        props! { today => today.to_string(), pillars },
    ))
}
