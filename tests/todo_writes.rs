mod support;

use app::brain::hash_line;
use laravel::testing::prelude::*;
use support::brain::{Copy, writable};
use support::{SignedIn, Team};

const ALPHA: &str = "projects/alpha/Roadmap.md";

fn todo_ref(copy: &Copy, text: &str) -> Vec<(String, String)> {
    let source = copy.read(ALPHA);
    let (index, line) = source
        .split('\n')
        .enumerate()
        .find(|(_, line)| line.starts_with(&format!("- [ ] {text} ")))
        .unwrap_or_else(|| panic!("no line {text:?}"));
    vec![
        ("id".into(), format!("{ALPHA}#{index}")),
        ("hash".into(), hash_line(line)),
    ]
}

fn with(mut fields: Vec<(String, String)>, extra: &[(&str, &str)]) -> Vec<(String, String)> {
    fields.extend(extra.iter().map(|(key, value)| (key.to_string(), value.to_string())));
    fields
}

#[laravel::test(app = writable)]
async fn ticking_a_todo_writes_it_done_and_offers_annuler(app: Application) {
    let team = Team::new();
    let copy = Copy::current();

    let response = app
        .post("/completions")
        .signed_in(&team)
        .from("/")
        .follow_redirects()
        .form(todo_ref(&copy, "Call the bank today"))
        .await;
    let head = copy.git(&["rev-parse", "HEAD"]);
    response
        .assert_ok()
        .assert_inertia()
        .flash("toast.message", "Fait : Call the bank today")
        .flash("toast.undo", head.as_str())
        .equals("todayTodos.0.text", "Book the doctor");
    assert!(
        copy.read(ALPHA)
            .contains("- [x] Call the bank today [due:: 2026-12-07] [est:: 15m] [done:: 2026-12-07]")
    );

    app.post("/undo")
        .signed_in(&team)
        .from("/")
        .follow_redirects()
        .form([("sha", head.as_str())])
        .await
        .assert_inertia()
        .equals("todayTodos.1.text", "Call the bank today");
}

#[laravel::test(app = writable)]
async fn creating_a_todo_adds_it_to_the_project(app: Application) {
    let team = Team::new();
    let copy = Copy::current();

    app.post("/todos")
        .signed_in(&team)
        .from("/")
        .follow_redirects()
        .form([
            ("folder", "projects/beta"),
            ("text", "Send the invoice"),
            ("due", "2026-12-15"),
            ("est", "45m"),
        ])
        .await
        .assert_inertia()
        .flash("toast.message", "Ajoutée : Send the invoice");
    assert!(
        copy.read("projects/beta/Roadmap.md")
            .contains("- [ ] Send the invoice [due:: 2026-12-15] [est:: 45m]\n")
    );
}

#[laravel::test(app = writable)]
async fn creating_a_todo_refuses_a_bad_due(app: Application) {
    let team = Team::new();
    let copy = Copy::current();

    app.post("/todos")
        .signed_in(&team)
        .from("/")
        .follow_redirects()
        .form([("folder", "projects/beta"), ("text", "x"), ("due", "bientôt")])
        .await
        .assert_inertia()
        .flash("toast.error", "Cette demande n'est pas valide.");
    assert_eq!(copy.commits(), "1");
}

#[laravel::test(app = writable)]
async fn postponing_moves_the_due(app: Application) {
    let team = Team::new();
    let copy = Copy::current();

    app.post("/postponements")
        .signed_in(&team)
        .from("/")
        .follow_redirects()
        .form(with(todo_ref(&copy, "Ship the beta"), &[("day", "2026-12-22")]))
        .await
        .assert_inertia()
        .flash("toast.message", "Reportée au 22 déc. : Ship the beta");
    assert!(
        copy.read(ALPHA)
            .contains("- [ ] Ship the beta [due:: 2026-12-22] [est:: 2h]")
    );
}

#[laravel::test(app = writable)]
async fn editing_a_todo_rewrites_it(app: Application) {
    let team = Team::new();
    let copy = Copy::current();

    app.put("/todos")
        .signed_in(&team)
        .from("/")
        .follow_redirects()
        .form(with(
            todo_ref(&copy, "Ship the beta"),
            &[("text", "Ship the beta v2"), ("due", "2027-01"), ("est", "3h")],
        ))
        .await
        .assert_inertia()
        .flash("toast.message", "Modifiée : Ship the beta v2");
    assert!(
        copy.read(ALPHA)
            .contains("- [ ] Ship the beta v2 [due:: 2027-01] [est:: 3h]")
    );
}

#[laravel::test(app = writable)]
async fn a_stale_todo_is_refused_with_a_plain_reason(app: Application) {
    let team = Team::new();
    let _copy = Copy::current();

    app.post("/completions")
        .signed_in(&team)
        .from("/")
        .follow_redirects()
        .form([("id", format!("{ALPHA}#4")), ("hash", "000000000000".into())])
        .await
        .assert_inertia()
        .flash("toast.error", "La page n'était plus à jour : recharge et réessaie.");
}

#[laravel::test]
async fn the_home_page_offers_folders_and_moves(app: Application) {
    let team = Team::new();
    let nine: laravel::time::Timestamp = "2026-12-07T09:00:00Z".parse().unwrap();
    app.travel_to(nine);

    app.get("/")
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("moves.0.label", "Demain")
        .equals("moves.0.day", "2026-12-08")
        .equals("folders.0.title", "Beta — a paused project")
        .equals("todayTodos.1.id", "projects/alpha/Roadmap.md#4")
        .has("todayTodos.1.hash");
}
