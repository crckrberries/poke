use std::{
    fs::{self, OpenOptions, create_dir_all},
    io::{Read, Write},
    path::PathBuf,
};

use serde::{Serialize, de::DeserializeOwned};
use thiserror::Error;

// TODO: so like
// this crate is normally meant to be like communication between the client(s) and the server
// but that's gonna be replaced by a custom protocol At some point
//
// this doesn't have anything to do with communication but it is something that's needed
// across the server, the daemon and the cli
//
// a proper approach would be to rename poke-common to poke-comm or something and then
// have the actual poke-common be just this but i don't feel like doing that right now

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("io error while reading/writing config")]
    Io(#[from] std::io::Error),

    #[error("couldn't deserialize file")]
    FileDeserialize(#[from] toml::de::Error),

    #[error("couldn't serialize config")]
    ConfigSerialize(#[from] toml::ser::Error),
}

pub trait Config: Serialize + DeserializeOwned {
    fn path() -> PathBuf;

    fn read_from_disk() -> Result<Option<Self>, ConfigError> {
        let Ok(mut file) = OpenOptions::new().read(true).open(Self::path()) else {
            return Ok(None);
        };

        let mut file_contents = String::new();
        file.read_to_string(&mut file_contents)?;

        Ok(Some(toml::from_str::<Self>(&file_contents)?))
    }

    fn write_to_disk(&self) -> Result<(), ConfigError> {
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

    fn write_tmp(&self) -> Result<(), ConfigError> {
        create_dir_all(Self::path().parent().unwrap())?;
        let mut file = OpenOptions::new()
            .truncate(true)
            .create(true)
            .read(true)
            .write(true)
            .open(Self::path().with_extension("toml.tmp"))?;

        file.write_all(toml::to_string_pretty(self)?.as_bytes())?;

        Ok(())
    }

    fn move_tmp(&self) -> Result<(), ConfigError> {
        fs::rename(Self::path(), Self::path().with_extension("toml.bak"))?;
        fs::rename(Self::path().with_extension("toml.tmp"), Self::path())?;

        Ok(())
    }
}
