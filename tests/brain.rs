mod support;

use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{SignedIn, Team};

fn monday(app: &Application) {
    let nine: Timestamp = "2026-12-07T09:00:00Z".parse().unwrap();
    app.travel_to(nine);
}

fn showing_private() -> Application {
    app::testing::configure()
        .with_env("BRAIN_SHOW_PRIVATE", "true")
        .create()
}

#[laravel::test]
async fn the_home_page_lists_dated_todos_by_day(app: Application) {
    let team = Team::new();
    monday(&app);

    app.get("/")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_dont_see("secret")
        .assert_inertia()
        .component("Todos/Index")
        .equals("today", "2026-12-07")
        .equals("overdue.0.text", "Month deadline")
        .equals("overdue.1.text", "Write the overdue report")
        .equals("overdue.1.dueLabel", "1 déc.")
        .equals("overdue.1.folderTitle", "Projet Alpha")
        .equals("todayTodos.0.text", "Book the doctor")
        .equals("todayTodos.0.estLabel", "5 min")
        .equals("todayTodos.1.text", "Call the bank today")
        .equals("upcoming.0.text", "Ship the beta")
        .equals("upcoming.1.dueLabel", "T1 2027")
        .equals("undated", 1);
}

#[laravel::test(app = showing_private)]
async fn the_home_page_shows_private_todos_only_when_asked(app: Application) {
    let team = Team::new();
    monday(&app);

    app.get("/")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_see("Family secret todo");
}

#[laravel::test]
async fn the_folders_page_lists_areas_and_projects(app: Application) {
    let team = Team::new();
    app.get("/folders")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_dont_see("Famille")
        .assert_inertia()
        .component("Folders/Index")
        .equals("areas.0.title", "Santé")
        .equals("areas.0.path", "areas/health")
        .equals("projects.0.title", "Beta — a paused project")
        .equals("projects.1.title", "Projet Alpha")
        .equals("projects.1.summary", "Le projet alpha, un projet de test")
        .equals("projects.1.open", 5);
}

#[laravel::test]
async fn a_note_renders_as_html(app: Application) {
    let team = Team::new();
    let response = app
        .get("/notes?path=resources/reference/Guide.md")
        .signed_in(&team)
        .await;

    response
        .assert_ok()
        .assert_inertia()
        .component("Notes/Show")
        .equals("path", "resources/reference/Guide.md")
        .equals("title", "Guide")
        .equals("crumbs.0.label", "resources")
        .satisfies("html", |html: String| {
            html.contains("<strong>bold</strong>") && !html.contains("<script")
        });
}

#[laravel::test]
async fn private_and_unsafe_notes_are_refused(app: Application) {
    let team = Team::new();
    app.get("/notes?path=areas/family/About.md")
        .signed_in(&team)
        .await
        .assert_not_found();
    app.get("/notes?path=../../README.md")
        .signed_in(&team)
        .await
        .assert_not_found();
    app.get("/notes?path=areas/health/files/Secret%20scan.md")
        .signed_in(&team)
        .await
        .assert_not_found();
    app.get("/notes?path=projects/alpha/Nope.md")
        .signed_in(&team)
        .await
        .assert_not_found();
    app.get("/notes").signed_in(&team).await.assert_bad_request();
}
