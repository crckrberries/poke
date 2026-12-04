use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FcmConfig {
    pub enabled: bool,
    pub fcm_project: String,
    pub key_path: String,
}
