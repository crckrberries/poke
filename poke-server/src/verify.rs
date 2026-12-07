use poke_common::config::{Config, ConfigError};
use std::{
    io::{BufRead, BufReader, Write},
    mem::MaybeUninit,
    net::TcpStream,
};

use poke_common::auth::{Auth, AuthResponse};
use thiserror::Error;
use uuid::Uuid;

use crate::user::{User, UserRegistry};

#[derive(Debug, Error)]
pub enum Error {
    #[error("io error while verifying")]
    Io(#[from] std::io::Error),

    #[error("config error while verifying")]
    Config(#[from] ConfigError),

    #[error("user registry error")]
    Registry(#[from] crate::user::Error),

    #[error("couldn't deserialize auth packet")]
    Deserialize(#[from] postcard::Error),

    #[error("connection dropped while authenticating")]
    LostConnection,
}

pub fn verify(
    users: &mut UserRegistry,
    stream: &mut TcpStream,
    reader: &mut BufReader<TcpStream>,
) -> Result<Auth, Error> {
    for packet in reader.split(0x00) {
        let auth: Auth = postcard::from_bytes_cobs(&mut packet?)?;

        if users.check_auth(&auth) {
            stream.write_all(&postcard::to_allocvec_cobs(&AuthResponse::Authenticated)?)?;
            return Ok(auth);
        }

        if !users.is_registered(&auth) {
            let mut token_buf: MaybeUninit<[u8; 36]> = MaybeUninit::uninit();
            let token = Uuid::new_v4()
                .hyphenated()
                .encode_lower_uninit(token_buf.as_mut())
                .to_owned();

            users.users.insert(
                auth.username,
                User {
                    token: token.clone(),
                    fid: None,
                },
            );

            users.write_tmp()?;

            stream.write_all(&postcard::to_allocvec_cobs(&AuthResponse::Registered(
                token,
            ))?)?;

            users.move_tmp()?;
        } else {
            stream.write_all(&postcard::to_allocvec_cobs(
                &AuthResponse::InvalidCredentials,
            )?)?;
        }
    }

    // TODO: this doesn't get called
    Err(Error::LostConnection)
}
