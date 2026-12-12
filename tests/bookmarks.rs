mod support;

use laravel::testing::prelude::*;
use support::brain::{Copy, writable};
use support::{SignedIn, Team};

#[laravel::test]
async fn favoris_show_pinned_first_then_folders(app: Application) {
    let team = Team::new();
    app.get("/bookmarks")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_dont_see("Une note en prose")
        .assert_inertia()
        .component("Bookmarks/Index")
        .equals("pinned.0.title", "Pinned tool")
        .equals("groups.0.path.0", "0 INBOX")
        .equals("groups.0.items.0.title", "Example news")
        .equals("groups.2.path.1", "Tech")
        .equals("groups.2.items.0.site", "go.example.dev");
}

#[laravel::test(app = writable)]
async fn a_favori_is_added_to_the_inbox_then_moved_keeping_its_fields_with_annuler(app: Application) {
    let team = Team::new();
    let copy = Copy::current();
    let post = |fields: Vec<(&'static str, &'static str)>| {
        app.post("/bookmarks")
            .signed_in(&team)
            .from("/bookmarks")
            .follow_redirects()
            .form(fields)
    };

    post(vec![
        ("action", "add"),
        ("url", "new.example.com/page"),
        ("title", "New page"),
    ])
    .await
    .assert_inertia()
    .flash("toast.message", "Favoris mis à jour : New page")
    .equals("groups.0.items.1.url", "https://new.example.com/page");
    let response = post(vec![
        ("action", "move"),
        ("n", "2"),
        ("item", "https://go.example.dev"),
        ("folder", "0 INBOX"),
    ])
    .await;
    let got = copy.read("resources/bookmarks/Bookmarks.md");
    assert!(
        got.contains("## 0 INBOX\n\n- [Example news](https://news.example.com)\n- [New page](https://new.example.com/page)\n- [Go docs](https://go.example.dev) [goal:: W-1] [project:: projects/alpha] [problem:: 2]\n\n## 3 RESOURCES"),
        "file:\n{got}"
    );
    let head = copy.git(&["rev-parse", "HEAD"]);
    response.assert_inertia().flash("toast.undo", head.as_str());

    app.post("/undo")
        .signed_in(&team)
        .from("/bookmarks")
        .follow_redirects()
        .form([("sha", head.as_str())])
        .await
        .assert_inertia()
        .equals("groups.2.items.0.title", "Go docs");

    post(vec![
        ("action", "move"),
        ("n", "0"),
        ("item", "https://stale.example"),
        ("folder", "0 INBOX"),
    ])
    .await
    .assert_inertia()
    .flash("toast.error", "La page n'était plus à jour : recharge et réessaie.");
}
