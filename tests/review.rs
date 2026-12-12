mod support;

use std::process::Command;

use laravel::testing::prelude::*;
use support::brain::{Copy, writable};
use support::{SignedIn, Team};

/// Appends text to a brain file and commits it on the given day.
fn commit_at(copy: &Copy, file: &str, text: &str, day: &str) {
    let old = copy.read(file);
    copy.write(file, &format!("{old}{text}"));
    let at = format!("{day}T10:00:00Z");
    for args in [
        vec!["add", "--", file],
        vec![
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-q",
            "-m",
            "hand edit",
        ],
    ] {
        let status = Command::new("git")
            .arg("-C")
            .arg(&copy.dir)
            .args(args)
            .env("GIT_AUTHOR_DATE", &at)
            .env("GIT_COMMITTER_DATE", &at)
            .status()
            .unwrap();
        assert!(status.success());
    }
}

#[laravel::test(app = writable)]
async fn echanger_ticks_the_reward_and_logs_the_points_in_one_commit_with_annuler(app: Application) {
    let team = Team::new();
    let copy = Copy::current();
    let (jeux, log) = ("resources/lists/Jeux.md", "resources/lists/Points Log.md");
    let redeem = |n: &'static str, item: &'static str| {
        app.post("/rewards/redemptions")
            .signed_in(&team)
            .from("/rewards")
            .follow_redirects()
            .form([("file", jeux), ("n", n), ("item", item)])
    };

    redeem("1", "Mario (58€)")
        .await
        .assert_inertia()
        .flash("toast.error", "Pas assez de points pour cet échange.");
    redeem("0", "Switch 2 (492€)")
        .await
        .assert_inertia()
        .flash("toast.error", "Cette demande n'est pas valide.");

    commit_at(&copy, log, "- 2026-12-02 · +300 · Bonus · Test\n", "2026-12-02");
    let before = copy.commits();
    let response = redeem("1", "Mario (58€)").await;
    let head = copy.git(&["rev-parse", "HEAD"]);
    response
        .assert_inertia()
        .flash("toast.message", "Échangé : Mario (58€) (-232 pts)")
        .flash("toast.undo", head.as_str())
        .equals("wallet.balance", 53);
    assert!(copy.read(jeux).contains("- [x] Mario (58€) [done:: 2026-12-07]\n"));
    assert!(
        copy.read(log)
            .ends_with("- 2026-12-07 · -232 · Loisirs · Mario (58€)\n")
    );
    assert_ne!(copy.commits(), before);
    let files = copy.git(&["show", "--name-only", "--format=", &head]);
    assert_eq!(files.lines().count(), 2, "one commit, two files: {files:?}");

    app.post("/undo")
        .signed_in(&team)
        .from("/rewards")
        .follow_redirects()
        .form([("sha", head.as_str())])
        .await
        .assert_inertia()
        .equals("wallet.balance", 285);
}

#[laravel::test(app = writable)]
async fn revue_lists_old_todos_and_brain_lines_to_fix(app: Application) {
    let team = Team::new();
    let copy = Copy::current();
    let file = "projects/alpha/Roadmap.md";
    commit_at(
        &copy,
        file,
        "- [ ] Old idea [est:: 10m]\n- [ ] Old but kept [kept:: 2026-12-01]\n",
        "2026-10-01",
    );
    commit_at(
        &copy,
        file,
        "- [ ] Bad slot [slot:: whenever]\n- [ ] Bad when [every:: day] [when:: lunchtime]\n- [ ] Unknown goal [goal:: Z-9]\n",
        "2026-12-06",
    );

    app.get("/review")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Review/Index")
        .equals("triage.total", 1)
        .equals("triage.items.0.text", "Old idea")
        .equals("triage.items.0.days", 67)
        .equals("issues.0.text", "Bad slot")
        .equals("issues.0.problem", "moment de la journée illisible : whenever")
        .equals("issues.1.text", "Bad when")
        .equals("issues.1.problem", "moment de la journée illisible : lunchtime")
        .equals("issues.2.text", "Unknown goal")
        .equals("issues.2.problem", "objectif inconnu : Z-9")
        .equals("issues.2.folder", "Projet Alpha");
}
