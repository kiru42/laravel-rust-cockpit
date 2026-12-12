mod support;

use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::brain::{Copy, writable};
use support::{SignedIn, Team};

fn monday(app: &Application) {
    let nine: Timestamp = "2026-12-07T09:00:00Z".parse().unwrap();
    app.travel_to(nine);
}

#[laravel::test]
async fn objectifs_show_each_pillars_goals(app: Application) {
    let team = Team::new();
    monday(&app);
    app.get("/goals")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Goals/Index")
        .equals("pillars.0.name", "Work")
        .equals("pillars.0.goals.0.id", "W-1")
        .equals("pillars.0.goals.0.pct", 25)
        .equals("pillars.0.goals.0.label", "En avance sur le plan")
        .equals("pillars.1.name", "Health");
}

#[laravel::test]
async fn recompenses_show_the_balance_karma_and_tiers(app: Application) {
    let team = Team::new();
    monday(&app);
    app.get("/rewards")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_dont_see("Private done")
        .assert_inertia()
        .component("Rewards/Index")
        .equals("wallet.balance", -15)
        .equals("wallet.karma", 25)
        .equals("lists.0.name", "Loisirs")
        .equals("lists.0.items.0.text", "Mario (58€)")
        .equals("tiers.0.text", "Switch 2 (492€)")
        .equals("tiers.0.karma", 100);
}

#[laravel::test(app = writable)]
async fn a_list_item_is_added_ticked_and_moved_with_annuler(app: Application) {
    let team = Team::new();
    let copy = Copy::current();
    let file = "resources/lists/Shopping.md";
    let post = |fields: Vec<(&'static str, &'static str)>| {
        let mut fields = fields;
        fields.push(("file", file));
        app.post("/lists/items")
            .signed_in(&team)
            .from("/lists")
            .follow_redirects()
            .form(fields)
    };

    post(vec![("action", "add"), ("text", "Tea")])
        .await
        .assert_inertia()
        .flash("toast.message", "Liste mise à jour : Tea");
    post(vec![("action", "toggle"), ("n", "0"), ("item", "Milk")])
        .await
        .assert_ok();
    let response = post(vec![("action", "move"), ("n", "3"), ("to", "0"), ("item", "Tea")]).await;
    let head = copy.git(&["rev-parse", "HEAD"]);
    response
        .assert_inertia()
        .equals("lists.1.items.0.text", "Tea")
        .flash("toast.undo", head.as_str());
    assert!(
        copy.read(file)
            .starts_with("# Shopping\n\n- [ ] Tea\n- [x] Milk [done:: 2026-12-07]\n")
    );

    app.post("/undo")
        .signed_in(&team)
        .from("/lists")
        .follow_redirects()
        .form([("sha", head.as_str())])
        .await
        .assert_inertia()
        .equals("lists.1.items.3.text", "Tea");
}
