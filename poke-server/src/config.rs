use std::path::PathBuf;

pub use poke_common::config::Config;
use serde::{Deserialize, Serialize};

use crate::fcm::config::FcmConfig;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ServerConfig {
    pub fcm: Option<FcmConfig>,
}

impl Config for ServerConfig {
    fn path() -> PathBuf {
        let config_dir: PathBuf = dirs::config_dir().unwrap().join("poke-server");
        config_dir.join("config.toml")
    }
}
