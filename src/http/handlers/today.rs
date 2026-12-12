use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::brain::{self, Todo};
use crate::config::brain::Brain;
use crate::config::services::Calendar;

/// « Aujourd'hui »: today's load against the free time, the next task, the 7 next days, what is due now.
pub async fn index(brain: Section<Brain>, calendar: Section<Calendar>) -> laravel::Result<Page> {
    let today = brain::today(laravel::now().timestamp());
    let brain = brain.open();
    let mut planner = tokio::task::spawn_blocking(move || brain.planner(today)).await??;
    planner.busy = calendar.busy();

    let week: Vec<_> = (0..7)
        .map(|i| {
            let mut load = planner.day(today.checked_add(i.days()).unwrap_or(today));
            load.items = None;
            load.routine_items = None;
            load
        })
        .collect();
    let t = today.to_string();
    let (mut due_now, mut focus): (Vec<Todo>, Vec<Todo>) = (Vec::new(), Vec::new());
    for todo in &planner.todos {
        let overdue = brain::period(&todo.due).is_some_and(|(_, end)| end < today);
        if todo.doing {
            focus.push(todo.clone());
        } else if overdue || todo.due == t || (!todo.plan.is_empty() && todo.plan <= t) {
            let mut todo = todo.clone();
            todo.due_label = brain::due_label(&todo.due, today);
            due_now.push(todo);
        }
    }
    due_now.sort_by_key(|todo| -brain::score(todo, today).0);

    let next: Value = match planner.next() {
        Some((mut todo, why)) => {
            todo.due_label = brain::due_label(&todo.due, today);
            json!({ "todo": todo, "why": why })
        }
        None => Value::Null,
    };

    Ok(inertia::render(
        "Today/Index",
        props! {
            today => t,
            load => planner.day(today),
            week,
            "dueNow" => due_now,
            focus,
            next,
            moves => brain::moves(today),
        },
    ))
}
