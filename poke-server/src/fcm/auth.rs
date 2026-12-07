use thiserror::Error;
use tokio::runtime::Runtime;
use yup_oauth2::{
    ServiceAccountAuthenticator, authenticator::DefaultAuthenticator, read_service_account_key,
};

#[derive(Debug, Error)]
pub enum Error {
    #[error("io error while authenticating with fcm")]
    Io(#[from] std::io::Error),

    #[error("oauth error while authenticating with fcm")]
    Oauth(#[from] yup_oauth2::Error),

    #[error("couldn't retrieve fcm token")]
    TokenGet,
}

pub struct FcmAuth {
    rt: Runtime,
    auth: DefaultAuthenticator,
}

impl FcmAuth {
    pub fn new(key_path: &str) -> Result<Self, Error> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;

        let auth = rt.block_on(async {
            let service_account_key = read_service_account_key(key_path).await.unwrap();
            let auth = ServiceAccountAuthenticator::builder(service_account_key)
                .build()
                .await;
            Ok::<_, Error>(auth)
        })??;

        Ok(Self { rt, auth })
    }

    pub fn get_token(&self) -> Result<String, Error> {
        let scopes = &["https://www.googleapis.com/auth/firebase.messaging"];
        let token = self.rt.block_on(self.auth.token(scopes))?;

        token.token().map(|t| t.to_string()).ok_or(Error::TokenGet)
    }
}
