mod support;

use app::brain::hash_line;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::brain::{Copy, writable};
use support::{SignedIn, Team};

fn monday(app: &Application) {
    let nine: Timestamp = "2026-12-07T09:00:00Z".parse().unwrap();
    app.travel_to(nine);
}

#[laravel::test]
async fn today_shows_the_load_the_next_task_and_seven_days(app: Application) {
    let team = Team::new();
    monday(&app);

    app.get("/today")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Today/Index")
        .equals("load.phrase", "1h prévues · 30 min en retard · 6h libres · reste 4h30")
        .equals("load.level", "ok")
        .equals("next.todo.text", "Write the overdue report")
        .equals("next.why.0", "en retard")
        .equals("week.1.day", "2026-12-08")
        .equals("week.1.cap", 30)
        .equals("dueNow.0.text", "Write the overdue report")
        .equals("dueNow.1.text", "Call the bank today");
}

#[laravel::test]
async fn the_planner_zooms_day_three_days_week_and_month(app: Application) {
    let team = Team::new();
    monday(&app);

    app.get("/week")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Week/Index")
        .equals("zoom", "week")
        .equals("days.0.day", "2026-12-07")
        .equals("days.6.day", "2026-12-13")
        .has_count("days", 7);
    app.get("/week?zoom=day&start=2026-12-08")
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("days.0.day", "2026-12-08")
        .has_count("days", 1);
    app.get("/week?zoom=3days")
        .signed_in(&team)
        .await
        .assert_inertia()
        .has_count("days", 3)
        .equals("next", "2026-12-10")
        .equals("prev", "2026-12-04");
    app.get("/week?zoom=month")
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("days.0.day", "2026-12-01")
        .equals("days.30.day", "2026-12-31")
        .has_count("days", 31)
        .equals("lead", 1);
    app.get("/week?zoom=year")
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("zoom", "week");
}

#[laravel::test(app = writable)]
async fn an_overloaded_day_is_red(app: Application) {
    // Tuesday has 30 min free; the 2h beta moved there runs past it
    let team = Team::new();
    let copy = Copy::current();
    let alpha = "projects/alpha/Roadmap.md";
    let source = copy.read(alpha);
    let (index, line) = source
        .split('\n')
        .enumerate()
        .find(|(_, line)| line.starts_with("- [ ] Ship the beta "))
        .unwrap();
    app.post("/postponements")
        .signed_in(&team)
        .from("/")
        .form([
            ("id", format!("{alpha}#{index}")),
            ("hash", hash_line(line)),
            ("day", "2026-12-08".into()),
        ])
        .await
        .assert_redirect();

    app.get("/week?zoom=day&start=2026-12-08")
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("days.0.level", "over")
        .equals(
            "days.0.phrase",
            "2h10 prévues · 30 min libres · dépasse de 1h40 — au-delà du temps libre",
        );
}
