use std::{collections::HashMap, path::PathBuf};

use poke_common::{auth::Auth, config::Config};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("io error while reading/writing registry")]
    Io(#[from] std::io::Error),

    #[error("couldn't serialize user registry")]
    Serialize(#[from] toml::ser::Error),

    #[error("couldn't deserialize user registry")]
    Deserialize(#[from] toml::de::Error),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct User {
    pub token: String,
    pub fid: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserRegistry {
    pub users: HashMap<String, User>,
}

impl Config for UserRegistry {
    fn path() -> PathBuf {
        let config_dir: PathBuf = dirs::config_dir().unwrap().join("poke-server");
        config_dir.join("registered_users.toml")
    }
}

impl UserRegistry {
    pub fn new() -> Self {
        Self {
            users: HashMap::new(),
        }
    }

    pub fn is_registered(&self, auth: &Auth) -> bool {
        self.users.contains_key(&auth.username)
    }

    pub fn check_auth(&self, auth: &Auth) -> bool {
        self.users
            .get(&auth.username)
            .is_some_and(|u| Some(&u.token) == auth.token.as_ref())
    }
}
