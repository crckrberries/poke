use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Auth {
    pub username: String,
    pub token: Option<String>,
    pub intent: Intent,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Intent {
    Send,
    ReceiveBroadcast,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum AuthResponse {
    Authenticated,
    Registered(String),
    InvalidCredentials,
}
