use laravel::model::model;
use laravel::time::Timestamp;

/// A browser that asked for the cockpit's notifications (Réglages › Notifications).
#[model]
pub struct PushSubscription {
    pub id: u64,
    pub endpoint: String,
    #[serde(skip)]
    pub endpoint_hash: String,
    #[serde(skip)]
    pub p256dh: String,
    #[serde(skip)]
    pub auth: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Keys a subscription (an endpoint is too long for a unique index).
pub fn endpoint_hash(endpoint: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(endpoint.as_bytes()))
}
