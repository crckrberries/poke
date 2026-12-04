use std::{
    collections::HashMap,
    fs::{OpenOptions, create_dir_all},
    io::{Read, Write},
    path::PathBuf,
};

use poke_common::auth::Auth;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("couldn't serialize user registry: {0}")]
    Serialize(#[from] toml::ser::Error),

    #[error("couldn't deserialize user registry: {0}")]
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

    pub fn path() -> PathBuf {
        let config_dir: PathBuf = dirs::config_dir().unwrap().join("poke-server");
        config_dir.join("registered_users.toml")
    }

    pub fn read_from_disk() -> Result<Option<Self>, Error> {
        let Ok(mut file) = OpenOptions::new().read(true).open(Self::path()) else {
            return Ok(None);
        };

        let mut file_contents = String::new();
        file.read_to_string(&mut file_contents)?;

        Ok(Some(toml::from_str::<Self>(&file_contents)?))
    }

    pub fn write_to_disk(&self) -> Result<(), Error> {
        create_dir_all(Self::path().parent().unwrap())?;
        let mut file = OpenOptions::new()
            .truncate(true)
            .create(true)
            .read(true)
            .write(true)
            .open(Self::path())?;

        file.write_all(toml::to_string_pretty(self)?.as_bytes())?;

        Ok(())
    }
}
