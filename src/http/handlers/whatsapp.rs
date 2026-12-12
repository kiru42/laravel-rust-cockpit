//! WhatsApp: the inbox (read only), drafts, a draft proposed by « Demander au brain », sending on click only.
//! Only the fake client exists: the page says « Non lié » until the owner chooses the library.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use tokio::sync::Mutex;

use crate::config::ask::Ask;
use crate::config::whatsapp::WhatsApp;
use crate::http::handlers::asks;
use crate::http::handlers::writes::Toast;
use crate::whatsapp::{Fake, Inbox, demo};

static INBOXES: Mutex<Option<HashMap<PathBuf, Arc<Inbox>>>> = Mutex::const_new(None);

/// The inbox of this instance, opened once per folder; None while the connector is off.
async fn inbox(settings: &WhatsApp) -> laravel::Result<Option<Arc<Inbox>>> {
    if !settings.fake {
        return Ok(None);
    }
    let mut inboxes = INBOXES.lock().await;
    let inboxes = inboxes.get_or_insert_with(HashMap::new);
    if let Some(inbox) = inboxes.get(&settings.dir) {
        return Ok(Some(inbox.clone()));
    }
    let fake = Arc::new(Fake::default());
    let inbox = Inbox::open(&settings.dir, fake.clone())
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    let _ = inbox.connect();
    inbox.wait(demo(&fake)).await;
    inboxes.insert(settings.dir.clone(), inbox.clone());
    Ok(Some(inbox))
}

#[derive(Serialize)]
struct Status {
    state: &'static str,
    label: &'static str,
}

fn status(inbox: Option<&Arc<Inbox>>) -> Status {
    match inbox {
        None => Status {
            state: "disabled",
            label: "Non lié — bibliothèque à choisir par le propriétaire",
        },
        Some(inbox) if !inbox.connected() => Status {
            state: "offline",
            label: "Non connecté : aucun appareil lié ou WhatsApp injoignable",
        },
        Some(_) => Status {
            state: "connected",
            label: "Connecté",
        },
    }
}

fn toast(message: &str, error: bool) -> laravel::Result<Redirect> {
    let toast = if error {
        Toast {
            error: message.to_owned(),
            ..Toast::default()
        }
    } else {
        Toast {
            message: message.to_owned(),
            ..Toast::default()
        }
    };
    inertia::flash("toast", toast)?;
    Ok(Redirect::back())
}

fn failed(error: crate::whatsapp::Error) -> laravel::Error {
    laravel::Error::msg(error.to_string())
}

#[laravel::query]
pub struct ChatQuery {
    #[validate(max_length(128))]
    chat: Option<String>,
}

/// The conversations, one chat's messages and its draft. Nothing is ever sent from here.
pub async fn index(
    Query(query): Query<ChatQuery>,
    settings: Section<WhatsApp>,
    ask: Section<Ask>,
) -> laravel::Result<Page> {
    let inbox = inbox(&settings).await?;
    let (mut chats, mut messages, mut draft) = (Vec::new(), Vec::new(), String::new());
    if let Some(inbox) = &inbox {
        chats = inbox.chats().await.map_err(failed)?;
        if let Some(chat) = query.chat.as_deref().filter(|chat| !chat.is_empty()) {
            messages = inbox.messages(chat).await.map_err(failed)?;
            draft = inbox.draft(chat).await.map_err(failed)?;
        }
    }
    Ok(inertia::render(
        "WhatsApp/Index",
        props! {
            status => status(inbox.as_ref()),
            "autoReply" => false,
            "canDraft" => ask.engine.is_some(),
            chats,
            chat => query.chat.unwrap_or_default(),
            messages,
            draft,
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreDraft {
    #[validate(required, max_length(128))]
    chat: String,
    #[validate(max_length(4000))]
    text: Option<String>,
}

/// Keeps a draft. Nothing is sent.
pub async fn store_draft(settings: Section<WhatsApp>, Valid(form): Valid<StoreDraft>) -> laravel::Result<Redirect> {
    let Some(inbox) = inbox(&settings).await? else {
        return toast("WhatsApp n'est pas lié sur cette instance.", true);
    };
    inbox
        .save_draft(&form.chat, &form.text.unwrap_or_default())
        .await
        .map_err(failed)?;
    toast("Brouillon gardé.", false)
}

const DRAFT_SYSTEM: &str = "Tu rédiges un brouillon de réponse WhatsApp pour le propriétaire : en français, court, naturel, au \
                            ton de la conversation. Réponds seulement par le texte du message, sans guillemets.";

#[laravel::input]
#[validate(anyone)]
pub struct StoreSuggestion {
    #[validate(required, max_length(128))]
    chat: String,
}

/// Proposes a draft through « Demander au brain », under the same hourly limit and monthly cap; only kept, never sent.
pub async fn store_suggestion(
    settings: Section<WhatsApp>,
    ask: Section<Ask>,
    Valid(form): Valid<StoreSuggestion>,
) -> laravel::Result<Redirect> {
    let Some(inbox) = inbox(&settings).await? else {
        return toast("WhatsApp n'est pas lié sur cette instance.", true);
    };
    let Some(engine) = ask.engine() else {
        return toast("Demander au brain n'est pas branché sur cette instance.", true);
    };
    let mut messages = inbox.messages(&form.chat).await.map_err(failed)?;
    if messages.is_empty() {
        return toast("Cette conversation est vide.", true);
    }
    if let Some(reason) = asks::budget(&ask).await? {
        return toast(&reason, true);
    }
    let skip = messages.len().saturating_sub(20);
    messages.drain(..skip);
    let conversation: String = messages
        .iter()
        .map(|message| format!("{} : {}\n", if message.from_me { "Moi" } else { "Eux" }, message.text))
        .collect();
    let Ok(reply) = engine.complete(DRAFT_SYSTEM, &conversation).await else {
        return toast("Aucun moteur n'a pu répondre. Réessaie dans un moment.", true);
    };
    asks::spend(reply.cost_usd).await?;
    inbox.save_draft(&form.chat, reply.text.trim()).await.map_err(failed)?;
    toast("Brouillon proposé : relis-le avant d'envoyer.", false)
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreMessage {
    #[validate(required, max_length(128))]
    chat: String,
    #[validate(required, max_length(4000))]
    text: String,
}

/// Sends a message: only from the owner's click on « Envoyer ».
pub async fn store_message(settings: Section<WhatsApp>, Valid(form): Valid<StoreMessage>) -> laravel::Result<Redirect> {
    let Some(inbox) = inbox(&settings).await? else {
        return toast("WhatsApp n'est pas lié sur cette instance : rien n'est parti.", true);
    };
    if inbox.send(&form.chat, &form.text).await.is_err() {
        return toast("Le message n'est pas parti : WhatsApp n'est pas connecté.", true);
    }
    toast("Message envoyé.", false)
}
