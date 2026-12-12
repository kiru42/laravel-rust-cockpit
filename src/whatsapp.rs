//! cockpit-rust's WhatsApp connector: a `WhatsAppClient` trait, an inbox kept in its own SQLite file, drafts,
//! and sending only on the owner's click. No auto-reply. The library behind the trait is still to choose by the owner
//! (whatsapp-rust, a whatsmeow sidecar, or the TS cockpit): only a fake client exists, with fictional chats, for tests
//! and the dev demo. Raw messages never go to git, the brain or the logs (logs carry ids and counts only).

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use laravel::time::Timestamp;
use serde::Serialize;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};
use tokio::sync::{mpsc, watch};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// No device is linked yet (the link, a QR scan, is done by the owner, never automatically).
    #[error("whatsapp: no linked device")]
    NotLinked,
    /// The client is not connected (disabled, not linked, or offline).
    #[error("whatsapp: not connected")]
    NotConnected,
    #[error("whatsapp: empty message")]
    Empty,
    #[error("whatsapp: store: {0}")]
    Store(#[from] sqlx::Error),
    #[error("whatsapp: {0}")]
    Io(#[from] std::io::Error),
}

/// One WhatsApp message, as the inbox keeps it.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub chat: String,
    pub chat_name: String,
    pub sender: String,
    pub from_me: bool,
    pub text: String,
    pub at: Option<Timestamp>,
}

/// What a client reports: a message, or the end of the session.
#[derive(Debug, Clone)]
pub enum Event {
    Message(Message),
    LoggedOut,
}

/// A WhatsApp session. `connect` never links a new device; `send` is called only from a click.
pub trait WhatsAppClient: Send + Sync {
    fn connect(&self) -> Result<(), Error>;
    /// The client's events, handed over once (to the inbox).
    fn events(&self) -> Option<mpsc::UnboundedReceiver<Event>>;
    fn send(&self, chat: &str, text: &str) -> Result<String, Error>;
    fn logout(&self) -> Result<(), Error>;
}

/// A client for tests and demos: fictional messages pushed by `receive`, sends recorded, no network.
pub struct Fake {
    sender: mpsc::UnboundedSender<Event>,
    receiver: Mutex<Option<mpsc::UnboundedReceiver<Event>>>,
    connected: Mutex<bool>,
    pub sent: Mutex<Vec<Message>>,
}

impl Default for Fake {
    fn default() -> Self {
        let (sender, receiver) = mpsc::unbounded_channel();
        Self {
            sender,
            receiver: Mutex::new(Some(receiver)),
            connected: Mutex::new(false),
            sent: Mutex::default(),
        }
    }
}

impl Fake {
    /// Delivers a fictional incoming message.
    pub fn receive(&self, message: Message) {
        let _ = self.sender.send(Event::Message(message));
    }
}

impl WhatsAppClient for Fake {
    fn connect(&self) -> Result<(), Error> {
        *self.connected.lock().unwrap_or_else(|e| e.into_inner()) = true;
        Ok(())
    }

    fn events(&self) -> Option<mpsc::UnboundedReceiver<Event>> {
        self.receiver.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    fn send(&self, chat: &str, text: &str) -> Result<String, Error> {
        if !*self.connected.lock().unwrap_or_else(|e| e.into_inner()) {
            return Err(Error::NotConnected);
        }
        let mut sent = self.sent.lock().unwrap_or_else(|e| e.into_inner());
        let id = format!("fake-{}", sent.len() + 1);
        sent.push(Message {
            id: id.clone(),
            chat: chat.to_owned(),
            text: text.to_owned(),
            from_me: true,
            ..Message::default()
        });
        Ok(id)
    }

    fn logout(&self) -> Result<(), Error> {
        *self.connected.lock().unwrap_or_else(|e| e.into_inner()) = false;
        Ok(())
    }
}

/// Fills a fake client with fictional conversations (tests and the dev demo only); how many messages.
pub fn demo(fake: &Fake) -> usize {
    let at: Timestamp = "2026-12-07T08:00:00Z".parse().expect("a valid instant");
    let messages = [
        (
            "demo-1",
            "10000000002@s.whatsapp.net",
            "Bob Fictif",
            "Tu as reçu le document ?",
            0,
        ),
        (
            "demo-2",
            "10000000001@s.whatsapp.net",
            "Alice Exemple",
            "Salut ! On se voit demain ?",
            3600,
        ),
    ];
    for (id, chat, name, text, after) in messages {
        fake.receive(Message {
            id: id.into(),
            chat: chat.into(),
            chat_name: name.into(),
            sender: chat.into(),
            from_me: false,
            text: text.into(),
            at: Timestamp::from_second(at.as_second() + after).ok(),
        });
    }
    messages.len()
}

/// A conversation of the inbox, newest first.
#[derive(Debug, Clone, Serialize)]
pub struct Chat {
    pub jid: String,
    pub name: String,
    pub last: String,
    pub at: Option<Timestamp>,
}

const SCHEMA: [&str; 4] = [
    "CREATE TABLE IF NOT EXISTS chats (jid TEXT PRIMARY KEY, name TEXT NOT NULL DEFAULT '', last_at INTEGER NOT NULL DEFAULT 0)",
    "CREATE TABLE IF NOT EXISTS messages (chat TEXT NOT NULL, id TEXT NOT NULL, sender TEXT NOT NULL DEFAULT '', from_me INTEGER NOT NULL DEFAULT 0, text TEXT NOT NULL DEFAULT '', at INTEGER NOT NULL, PRIMARY KEY (chat, id))",
    "CREATE INDEX IF NOT EXISTS messages_chat_at ON messages (chat, at)",
    "CREATE TABLE IF NOT EXISTS drafts (chat TEXT PRIMARY KEY, text TEXT NOT NULL, updated_at INTEGER NOT NULL)",
];

/// Keeps the messages of a client in its own SQLite file (dir 0700, file 0600) and sends only when asked.
pub struct Inbox {
    db: SqlitePool,
    client: Arc<dyn WhatsAppClient>,
    connected: Mutex<bool>,
    seen: watch::Sender<usize>,
}

fn millis(at: Option<Timestamp>) -> i64 {
    at.unwrap_or_else(Timestamp::now).as_millisecond()
}

fn instant(ms: i64) -> Option<Timestamp> {
    Timestamp::from_millisecond(ms).ok()
}

impl Inbox {
    /// Opens (or creates) `dir/messages.db` for `client`. Nothing connects until `connect`.
    pub async fn open(dir: &Path, client: Arc<dyn WhatsAppClient>) -> Result<Arc<Self>, Error> {
        std::fs::create_dir_all(dir)?;
        let file = dir.join("messages.db");
        if !file.exists() {
            std::fs::File::create(&file)?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600))?;
        }
        let options = SqliteConnectOptions::new()
            .filename(&file)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(5));
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;
        for statement in SCHEMA {
            sqlx::query(statement).execute(&db).await?;
        }
        Ok(Arc::new(Self {
            db,
            client,
            connected: Mutex::new(false),
            seen: watch::channel(0).0,
        }))
    }

    /// Whether the client is connected (sending is possible).
    pub fn connected(&self) -> bool {
        *self.connected.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Connects the client (an existing link only) and starts storing its events.
    pub fn connect(self: &Arc<Self>) -> Result<(), Error> {
        if let Err(error) = self.client.connect() {
            tracing::warn!(reason = %error, "whatsapp: not connected");
            return Err(error);
        }
        *self.connected.lock().unwrap_or_else(|e| e.into_inner()) = true;
        if let Some(mut events) = self.client.events() {
            let inbox = Arc::clone(self);
            tokio::spawn(async move {
                while let Some(event) = events.recv().await {
                    match event {
                        Event::Message(message) => {
                            if inbox.store(&message).await.is_err() {
                                tracing::warn!(id = message.id, "whatsapp: message not stored");
                            }
                        }
                        Event::LoggedOut => {
                            *inbox.connected.lock().unwrap_or_else(|e| e.into_inner()) = false;
                            tracing::warn!("whatsapp: logged out");
                        }
                    }
                    inbox.seen.send_modify(|seen| *seen += 1);
                }
            });
        }
        tracing::info!("whatsapp: connected");
        Ok(())
    }

    /// Waits until `n` events were handled (tests and the demo), two seconds at most.
    pub async fn wait(&self, n: usize) {
        let mut seen = self.seen.subscribe();
        let _ = tokio::time::timeout(Duration::from_secs(2), seen.wait_for(|seen| *seen >= n)).await;
    }

    async fn store(&self, message: &Message) -> Result<(), Error> {
        let at = millis(message.at);
        let mut tx = self.db.begin().await?;
        let inserted = sqlx::query(
            "INSERT OR IGNORE INTO messages (chat, id, sender, from_me, text, at) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&message.chat)
        .bind(&message.id)
        .bind(&message.sender)
        .bind(message.from_me)
        .bind(&message.text)
        .bind(at)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        sqlx::query(
            "INSERT INTO chats (jid, name, last_at) VALUES (?, ?, ?) ON CONFLICT (jid) DO UPDATE SET \
             name = CASE WHEN excluded.name <> '' THEN excluded.name ELSE chats.name END, \
             last_at = MAX(chats.last_at, excluded.last_at)",
        )
        .bind(&message.chat)
        .bind(&message.chat_name)
        .bind(at)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        if inserted > 0 {
            tracing::info!(id = message.id, from_me = message.from_me, "whatsapp: message stored");
        }
        Ok(())
    }

    /// The conversations, the most recent first, with their last message.
    pub async fn chats(&self) -> Result<Vec<Chat>, Error> {
        let rows: Vec<(String, String, i64, String)> = sqlx::query_as(
            "SELECT c.jid, c.name, c.last_at, \
             COALESCE((SELECT text FROM messages m WHERE m.chat = c.jid ORDER BY at DESC LIMIT 1), '') \
             FROM chats c ORDER BY c.last_at DESC LIMIT 100",
        )
        .fetch_all(&self.db)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(jid, name, at, last)| Chat {
                name: if name.is_empty() { jid.clone() } else { name },
                jid,
                last,
                at: instant(at),
            })
            .collect())
    }

    /// A chat's last 200 messages, oldest first.
    pub async fn messages(&self, chat: &str) -> Result<Vec<Message>, Error> {
        let rows: Vec<(String, String, String, bool, String, i64)> = sqlx::query_as(
            "SELECT id, chat, sender, from_me, text, at FROM \
             (SELECT * FROM messages WHERE chat = ? ORDER BY at DESC LIMIT 200) ORDER BY at",
        )
        .bind(chat)
        .fetch_all(&self.db)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, chat, sender, from_me, text, at)| Message {
                id,
                chat,
                sender,
                from_me,
                text,
                at: instant(at),
                ..Message::default()
            })
            .collect())
    }

    /// A chat's saved draft ("" when none).
    pub async fn draft(&self, chat: &str) -> Result<String, Error> {
        let text: Option<(String,)> = sqlx::query_as("SELECT text FROM drafts WHERE chat = ?")
            .bind(chat)
            .fetch_optional(&self.db)
            .await?;
        Ok(text.map(|(text,)| text).unwrap_or_default())
    }

    /// Keeps a draft for a chat (an empty text removes it). Nothing is sent.
    pub async fn save_draft(&self, chat: &str, text: &str) -> Result<(), Error> {
        if text.is_empty() {
            sqlx::query("DELETE FROM drafts WHERE chat = ?")
                .bind(chat)
                .execute(&self.db)
                .await?;
            return Ok(());
        }
        sqlx::query(
            "INSERT INTO drafts (chat, text, updated_at) VALUES (?, ?, ?) \
             ON CONFLICT (chat) DO UPDATE SET text = excluded.text, updated_at = excluded.updated_at",
        )
        .bind(chat)
        .bind(text)
        .bind(Timestamp::now().as_millisecond())
        .execute(&self.db)
        .await?;
        tracing::info!(chat, chars = text.chars().count(), "whatsapp: draft saved");
        Ok(())
    }

    /// Sends `text` to `chat` (only from the owner's click), stores it and clears the chat's draft.
    pub async fn send(&self, chat: &str, text: &str) -> Result<String, Error> {
        if !self.connected() {
            return Err(Error::NotConnected);
        }
        if text.is_empty() {
            return Err(Error::Empty);
        }
        let id = self.client.send(chat, text).inspect_err(|_| {
            tracing::warn!(chat, "whatsapp: send failed");
        })?;
        tracing::info!(id, chat, "whatsapp: sent");
        self.store(&Message {
            id: id.clone(),
            chat: chat.to_owned(),
            from_me: true,
            text: text.to_owned(),
            ..Message::default()
        })
        .await?;
        self.save_draft(chat, "").await?;
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("cockpit-rust-wa-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }

    #[test]
    fn the_store_is_its_own_private_file() {
        runtime().block_on(async {
            use std::os::unix::fs::PermissionsExt;
            let dir = dir("private");
            Inbox::open(&dir, Arc::new(Fake::default())).await.unwrap();
            let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&dir), 0o700);
            assert_eq!(mode(&dir.join("messages.db")), 0o600);
            std::fs::remove_dir_all(dir).unwrap();
        });
    }

    #[test]
    fn incoming_messages_are_stored_and_never_answered() {
        runtime().block_on(async {
            let dir = dir("incoming");
            let fake = Arc::new(Fake::default());
            let inbox = Inbox::open(&dir, fake.clone()).await.unwrap();
            inbox.connect().unwrap();
            inbox.wait(demo(&fake)).await;

            let chats = inbox.chats().await.unwrap();
            assert_eq!(chats.len(), 2);
            assert_eq!(
                (chats[0].name.as_str(), chats[0].last.as_str()),
                ("Alice Exemple", "Salut ! On se voit demain ?")
            );
            assert!(fake.sent.lock().unwrap().is_empty(), "no auto-reply");
            std::fs::remove_dir_all(dir).unwrap();
        });
    }

    #[test]
    fn a_draft_is_kept_until_sent_on_click() {
        runtime().block_on(async {
            let dir = dir("draft");
            let fake = Arc::new(Fake::default());
            let inbox = Inbox::open(&dir, fake.clone()).await.unwrap();
            let alice = "10000000001@s.whatsapp.net";
            assert!(matches!(inbox.send(alice, "x").await, Err(Error::NotConnected)));

            inbox.connect().unwrap();
            inbox.save_draft(alice, "À demain !").await.unwrap();
            assert_eq!(inbox.draft(alice).await.unwrap(), "À demain !");
            assert!(fake.sent.lock().unwrap().is_empty(), "a draft is never sent");

            inbox.send(alice, "À demain !").await.unwrap();
            assert_eq!(fake.sent.lock().unwrap().len(), 1);
            assert_eq!(inbox.draft(alice).await.unwrap(), "");
            let messages = inbox.messages(alice).await.unwrap();
            assert!(messages[0].from_me && messages[0].text == "À demain !");
            std::fs::remove_dir_all(dir).unwrap();
        });
    }
}
