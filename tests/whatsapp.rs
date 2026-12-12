mod support;

use laravel::testing::prelude::*;
use support::{SignedIn, Team};

const ALICE: &str = "10000000001@s.whatsapp.net";
const ALICE_URL: &str = "/whatsapp?chat=10000000001%40s.whatsapp.net";

#[laravel::test]
async fn whatsapp_is_disabled_and_says_it_is_not_linked(app: Application) {
    let team = Team::new();
    app.get("/whatsapp")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_inertia()
        .component("WhatsApp/Index")
        .equals("status.state", "disabled")
        .equals("status.label", "Non lié — bibliothèque à choisir par le propriétaire")
        .equals("autoReply", false);
    app.post("/whatsapp/messages")
        .signed_in(&team)
        .from("/whatsapp")
        .follow_redirects()
        .form([("chat", ALICE), ("text", "Bonjour")])
        .await
        .assert_inertia()
        .flash(
            "toast.error",
            "WhatsApp n'est pas lié sur cette instance : rien n'est parti.",
        );
}

fn with_fake_client() -> Application {
    let dir = std::env::temp_dir().join(format!("cockpit-rust-wa-feature-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    app::testing::configure()
        .with_env("WHATSAPP_CLIENT", "fake")
        .with_env("WHATSAPP_DIR", dir.to_str().unwrap())
        .with_env("ASK_ENGINE", "fake")
        .with_env("ASK_FAKE_TEXT", "Avec plaisir, à demain !")
        .create()
}

#[laravel::test(app = with_fake_client)]
async fn whatsapp_with_the_fake_client_drafts_then_sends_only_on_click(app: Application) {
    let team = Team::new();
    app.get("/whatsapp")
        .signed_in(&team)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("status.state", "connected")
        .equals("chats.0.name", "Alice Exemple");
    app.get(ALICE_URL)
        .signed_in(&team)
        .await
        .assert_inertia()
        .equals("messages.0.text", "Salut ! On se voit demain ?")
        .equals("messages.0.fromMe", false);

    let post = |path: &'static str, fields: Vec<(&'static str, &'static str)>| {
        app.post(path)
            .signed_in(&team)
            .from(ALICE_URL)
            .follow_redirects()
            .form(fields)
    };
    post("/whatsapp/drafts/suggestions", vec![("chat", ALICE)])
        .await
        .assert_inertia()
        .flash("toast.message", "Brouillon proposé : relis-le avant d'envoyer.")
        .equals("draft", "Avec plaisir, à demain !")
        .missing("messages.1");
    post("/whatsapp/drafts", vec![("chat", ALICE), ("text", "Avec plaisir !")])
        .await
        .assert_inertia()
        .equals("draft", "Avec plaisir !");
    post("/whatsapp/messages", vec![("chat", ALICE), ("text", "Avec plaisir !")])
        .await
        .assert_inertia()
        .flash("toast.message", "Message envoyé.")
        .equals("messages.1.text", "Avec plaisir !")
        .equals("messages.1.fromMe", true)
        .equals("draft", "");
}
