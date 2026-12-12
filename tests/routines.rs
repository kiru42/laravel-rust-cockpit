mod support;

use app::brain::hash_line;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::brain::{Copy, writable};
use support::{SignedIn, Team};

#[laravel::test]
async fn the_routines_page_groups_todays_routines_by_part_of_the_day(app: Application) {
    let team = Team::new();
    let nine: Timestamp = "2026-12-07T09:00:00Z".parse().unwrap();
    app.travel_to(nine);

    app.get("/routines")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_dont_see("Family dinner")
        .assert_inertia()
        .component("Routines/Index")
        .equals("groups.0.label", "Matin")
        .equals("groups.0.routines.0.name", "Stretch")
        .equals("groups.1.label", "Après-midi")
        .equals("groups.2.label", "Soir")
        .equals("groups.3.label", "N'importe quand")
        .equals("groups.3.routines.0.name", "Daily standup")
        .equals("later.0.name", "Weekly review");
}

#[laravel::test(app = writable)]
async fn validating_a_routine_writes_the_routine_log(app: Application) {
    let team = Team::new();
    let copy = Copy::current();
    let alpha = "projects/alpha/Roadmap.md";
    let source = copy.read(alpha);
    let (index, line) = source
        .split('\n')
        .enumerate()
        .find(|(_, line)| line.contains("Daily standup"))
        .unwrap();

    app.post("/checkins")
        .signed_in(&team)
        .from("/routines")
        .follow_redirects()
        .form([
            ("id", format!("{alpha}#{index}")),
            ("hash", hash_line(line)),
            ("done", "1".into()),
        ])
        .await
        .assert_inertia()
        .flash("toast.message", "Validée : Daily standup")
        .equals("groups.3.routines.0.doneToday", true);
    assert!(
        copy.read("projects/alpha/Routine Log.md")
            .contains("- 2026-12-07 · Daily standup\n")
    );
}
