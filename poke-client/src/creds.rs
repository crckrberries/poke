use std::io::BufRead;
use std::io::BufReader;
use std::net::TcpStream;
use std::{io::Write, path::PathBuf};

use poke_common::auth::Auth;
use poke_common::auth::AuthResponse;
use poke_common::auth::Intent;
use poke_common::config::Config;
use poke_common::config::ConfigError;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Serialize, Deserialize)]
pub struct Credentials {
    pub username: String,
    pub token: Option<String>,
}
impl Config for Credentials {
    fn path() -> PathBuf {
        let config_dir: PathBuf = dirs::config_dir().unwrap().join("poke");
        config_dir.join("creds.toml")
    }
}

#[derive(Debug, Error)]
pub enum AuthenticateError {
    #[error("io error while authenticating")]
    IoError(#[from] std::io::Error),

    #[error("serialization error while authenticating")]
    SerializationError(#[from] postcard::Error),

    #[error("config write error while authenticating")]
    ConfigWriteError(#[from] ConfigError),

    #[error("invalid credentials")]
    InvalidCredentials,
}

pub fn authenticate(
    mut config: Credentials,
    stream: &mut TcpStream,
    intent: Intent,
) -> Result<(), AuthenticateError> {
    loop {
        stream.write_all(&postcard::to_allocvec_cobs(&Auth {
            username: config.username.clone(),
            token: config.token.clone(),
            intent,
        })?)?;

        let response: AuthResponse = postcard::from_bytes_cobs(
            &mut BufReader::new(&mut *stream).split(0x00).next().unwrap()?,
        )?;

        match response {
            AuthResponse::Authenticated => {
                break;
            }

            AuthResponse::Registered(token) => {
                config.token = Some(token);

                config.write_to_disk()?;
            }

            AuthResponse::InvalidCredentials => {
                return Err(AuthenticateError::InvalidCredentials);
            }
        }
    }

    Ok(())
}
