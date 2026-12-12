mod support;

use app::brain::{Change, Error};
use laravel::testing::prelude::*;
use support::brain::{Copy, writable};
use support::{SignedIn, Team};

const ROADMAP: &str = "projects/alpha/Roadmap.md";

#[laravel::test(app = writable)]
async fn annuler_undoes_a_cockpit_commit(app: Application) {
    let team = Team::new();
    let copy = Copy::current();
    let before = copy.read(ROADMAP);
    let commit = copy
        .brain()
        .apply(|tx| {
            tx.write(ROADMAP, &format!("{before}- [ ] x\n"))?;
            Ok::<_, Error>(Change::new(ROADMAP, "alpha", "add", "x"))
        })
        .unwrap();

    app.post("/undo")
        .signed_in(&team)
        .from("/")
        .follow_redirects()
        .form([("sha", commit.sha.as_str())])
        .await
        .assert_ok()
        .assert_inertia()
        .flash("toast.message", "Annulé.");

    assert_eq!(copy.read(ROADMAP), before);
}

#[laravel::test(app = writable)]
async fn annuler_refuses_a_commit_not_from_the_cockpit(app: Application) {
    let team = Team::new();
    let copy = Copy::current();
    let head = copy.git(&["rev-parse", "HEAD"]);

    app.post("/undo")
        .signed_in(&team)
        .from("/")
        .follow_redirects()
        .form([("sha", head.as_str())])
        .await
        .assert_ok()
        .assert_inertia()
        .flash(
            "toast.error",
            "Ce changement ne vient pas du cockpit : rien n'a été annulé.",
        );

    assert_eq!(copy.commits(), "1");
}
