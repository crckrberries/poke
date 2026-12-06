use std::path::PathBuf;

pub use poke_common::config::Config;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct ClientConfig {
    pub server: Option<String>,
}

impl Config for ClientConfig {
    fn path() -> PathBuf {
        let config_dir: PathBuf = dirs::config_dir().unwrap().join("poke");
        config_dir.join("config.toml")
    }
}
