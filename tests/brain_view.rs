mod support;

use laravel::testing::prelude::*;
use support::{SignedIn, Team};

fn showing_private() -> Application {
    app::testing::configure()
        .with_env("BRAIN_SHOW_PRIVATE", "true")
        .create()
}

#[laravel::test]
async fn the_brain_home_shows_where_to_start_and_its_health(app: Application) {
    let team = Team::new();
    app.get("/brain")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_dont_see("Passport")
        .assert_inertia()
        .component("Brain/Home")
        .equals("start.read.0.title", "Atomic Habits")
        .equals("start.sources.0.path", "resources/sources/2026-12-01 A talk.md")
        .equals("health.broken.0.to", "resources/reference/Missing.md")
        .equals("tops.0.label", "Projets");
}

#[laravel::test]
async fn the_brain_tree_hides_private_parts(app: Application) {
    let team = Team::new();
    app.get("/brain/tree")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_dont_see(r"areas\/finance")
        .assert_dont_see("Passport")
        .assert_inertia()
        .component("Brain/Tree")
        .equals("tree.folders.1.label", "Domaines");
}

#[laravel::test]
async fn the_brain_search_filters_by_scope(app: Application) {
    let team = Team::new();
    app.get("/brain/search?q=habits&scope=books")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Brain/Search")
        .equals("hits.0.title", "Atomic Habits")
        .has_count("hits", 1)
        .equals("counts.books", 1);
    app.get("/brain/search?q=habits&scope=nope")
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("scope", "all");
}

#[laravel::test(app = showing_private)]
async fn the_brain_map_can_hide_the_private(app: Application) {
    let team = Team::new();
    app.get("/brain/map")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_see(r"areas\/finance\/About.md") // the page JSON escapes `/`
        .assert_inertia()
        .component("Brain/Map");
    app.get("/brain/map?private=hide")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_dont_see(r"areas\/finance\/About.md")
        .assert_inertia()
        .equals("hidePrivate", true);
}
