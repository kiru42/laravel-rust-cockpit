mod support;

use laravel::testing::prelude::*;
use support::{SignedIn, Team};

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    let team = Team::new();

    app.get("/api/version")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}
