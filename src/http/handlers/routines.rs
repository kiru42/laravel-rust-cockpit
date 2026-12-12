use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::brain::{self, PARTS, Routine};
use crate::config::brain::Brain;

#[derive(Serialize)]
struct Group {
    part: &'static str,
    label: &'static str,
    routines: Vec<Routine>,
}

fn part_label(part: &str) -> &'static str {
    match part {
        "morning" => "Matin",
        "afternoon" => "Après-midi",
        "evening" => "Soir",
        _ => "N'importe quand",
    }
}

/// Today's routines by part of the day, and the ones not due today.
pub async fn index(brain: Section<Brain>) -> laravel::Result<Page> {
    let today = brain::today(laravel::now().timestamp());
    let brain = brain.open();
    let mut all = tokio::task::spawn_blocking(move || brain.routines(today)).await??;
    all.sort_by(|a, b| a.name.cmp(&b.name));

    let mut groups: Vec<Group> = PARTS
        .iter()
        .map(|part| Group {
            part,
            label: part_label(part),
            routines: Vec::new(),
        })
        .collect();
    let mut later = Vec::new();
    for routine in all {
        if !routine.due_today && !routine.done_today {
            later.push(routine);
        } else if let Some(group) = groups.iter_mut().find(|group| group.part == routine.part) {
            group.routines.push(routine);
        }
    }

    Ok(inertia::render(
        "Routines/Index",
        props! { today => today.to_string(), groups, later },
    ))
}
