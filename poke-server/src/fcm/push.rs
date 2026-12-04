use serde::{Deserialize, Serialize};
use thiserror::Error;
use ureq::http::StatusCode;

use crate::fcm::info::FcmState;

#[derive(Debug, Error)]
pub enum Error {
    #[error("token acquisition error: {0}")]
    Auth(#[from] crate::fcm::auth::Error),

    #[error("ureq error: {0}")]
    Ureq(#[from] ureq::Error),

    #[error("http status code {0}: {1}")]
    UnsuccessfulRequest(StatusCode, String),

    #[error("presumed stale token, error: {0}")]
    StaleToken(StatusCode, String),
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Payload<'a> {
    #[serde(borrow)]
    message: Message<'a>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Message<'a> {
    fid: &'a str,

    #[serde(borrow)]
    notification: Notification<'a>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Notification<'a> {
    title: &'a str,
    body: &'a str,
}

#[derive(Clone, Debug)]
pub struct FcmPushNotif<'a> {
    pub recipient: &'a str,
    pub title: &'a str,
    pub content: &'a str,
}

impl<'a> FcmPushNotif<'a> {
    pub fn new(recipient: &'a str, title: &'a str, content: &'a str) -> Self {
        Self {
            recipient,
            title,
            content,
        }
    }

    pub fn send(self, project: &str, token: &str) -> Result<(), Error> {
        let res = ureq::post(format!(
            "https://fcm.googleapis.com/v1/projects/{}/messages:send",
            project
        ))
        .header("Authorization", format!("Bearer {}", token))
        .config()
        .http_status_as_error(false)
        .build()
        .send_json(&Payload {
            message: Message {
                fid: self.recipient,
                notification: Notification {
                    title: self.title,
                    body: self.content,
                },
            },
        })?;

        let status = res.status();
        let body = res.into_body().read_to_string()?;

        if !status.is_success() {
            match status.as_u16() {
                401 if body.contains("UNAUTHENTICATED") => {
                    return Err(Error::StaleToken(status, body));
                }

                _ => return Err(Error::UnsuccessfulRequest(status, body)),
            }
        }

        Ok(())
    }
}

pub fn push_to(
    recipients: Vec<&String>,
    title: &str,
    content: &str,
    state: &mut FcmState,
) -> Result<(), Error> {
    let mut refreshed_token = false;

    for recipient in recipients {
        // eprintln!("pushing to {}", recipient);

        loop {
            let notif = FcmPushNotif::new(recipient, title, content);
            match notif.send(&state.info.project, &state.info.token) {
                Ok(()) => break,
                Err(error) => match error {
                    Error::StaleToken(_, _) if !refreshed_token => {
                        eprintln!("stale token, refreshing...");
                        state.info.token = state.auth.get_token()?;
                        refreshed_token = true;
                    }

                    _ => return Err(error),
                },
            }
        }
    }

    Ok(())
}
