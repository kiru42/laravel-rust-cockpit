mod support;

use laravel::testing::prelude::*;
use support::{SignedIn, Team};

#[laravel::test]
async fn the_language_is_french_by_default_and_kept_in_a_cookie(app: Application) {
    let team = Team::new();
    app.get("/today")
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("lang", "fr");

    app.post("/settings/language")
        .signed_in(&team)
        .from("/settings")
        .form([("lang", "en")])
        .await
        .assert_redirect_to("/settings")
        .assert_cookie("lang", "en");
    app.get("/today")
        .signed_in(&team)
        .cookie("lang", "en")
        .await
        .assert_inertia()
        .equals("lang", "en");

    app.post("/settings/language")
        .signed_in(&team)
        .from("/settings")
        .form([("lang", "de")])
        .await
        .assert_cookie_missing("lang");
}
