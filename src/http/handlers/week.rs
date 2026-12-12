use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::time::civil::Date;

use crate::brain;
use crate::config::brain::Brain;
use crate::config::services::Calendar;

#[laravel::query]
pub struct PlannerQuery {
    #[validate(max_length(10))]
    zoom: Option<String>,
    #[validate(max_length(10))]
    start: Option<String>,
}

fn add_days(day: Date, n: i64) -> Date {
    day.checked_add(n.days()).unwrap_or(day)
}

fn add_months(day: Date, n: i32) -> Date {
    day.checked_add(n.months()).unwrap_or(day)
}

/// The planner: the load and the content of each day, zoomed on a day, 3 days, a week or a month.
pub async fn index(
    Query(query): Query<PlannerQuery>,
    brain: Section<Brain>,
    calendar: Section<Calendar>,
) -> laravel::Result<Page> {
    let today = brain::today(laravel::now().timestamp());
    let start = query.start.as_deref().and_then(brain::valid_day).unwrap_or(today);
    let mut zoom = query.zoom.unwrap_or_default();
    let (first, n, prev, next) = match zoom.as_str() {
        "day" => (start, 1, add_days(start, -1), add_days(start, 1)),
        "3days" => (start, 3, add_days(start, -3), add_days(start, 3)),
        "month" => {
            let first = start.first_of_month();
            (
                first,
                i64::from(first.days_in_month()),
                add_months(first, -1),
                add_months(first, 1),
            )
        }
        _ => {
            zoom = "week".to_owned();
            let first = add_days(start, -i64::from((start.weekday().to_sunday_zero_offset() + 6) % 7));
            (first, 7, add_days(first, -7), add_days(first, 7))
        }
    };

    let brain = brain.open();
    let mut planner = tokio::task::spawn_blocking(move || brain.planner(today)).await??;
    planner.busy = calendar.busy();
    let days: Vec<_> = (0..n)
        .map(|i| {
            let mut load = planner.day(add_days(first, i));
            if let Some(items) = load.items.as_mut() {
                for todo in items {
                    todo.due_label = brain::due_label(&todo.due, today);
                }
            }
            if zoom == "month" {
                load.items = None;
                load.routine_items = None;
            }
            load
        })
        .collect();

    Ok(inertia::render(
        "Week/Index",
        props! {
            today => today.to_string(),
            zoom,
            start => first.to_string(),
            prev => prev.to_string(),
            next => next.to_string(),
            lead => (first.weekday().to_sunday_zero_offset() + 6) % 7,
            days,
        },
    ))
}
