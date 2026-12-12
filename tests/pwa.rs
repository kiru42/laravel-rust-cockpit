mod support;

use laravel::testing::prelude::*;
use support::{SignedIn, Team};

#[laravel::test]
async fn the_app_can_be_installed_with_the_cockpit_icon(app: Application) {
    let team = Team::new();
    app.get("/manifest.webmanifest")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_see(r#""short_name": "Cockpit Rust""#)
        .assert_see("/icons/icon-512.png");
    app.get("/icons/icon-192.png").signed_in(&team).await.assert_ok();
    app.get("/sw.js")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_see("networkFirst");
    app.get("/today")
        .signed_in(&team)
        .await
        .assert_see(r#"rel="manifest""#)
        .assert_see(r#"rel="apple-touch-icon""#);
}
