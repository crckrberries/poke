use crate::fcm::auth::FcmAuth;

#[derive(Clone, Debug)]
pub struct FcmInfo {
    pub project: String,
    pub token: String,
}

pub struct FcmState {
    pub info: FcmInfo,
    pub auth: FcmAuth,
}
