use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};
use serde_json::json;
use thiserror::Error;
use zeroize::Zeroizing;

use crate::{Account, Auth, AuthError, Secret, valid_name, valid_token, valid_uuid};

pub const MAX_HANDOFF_BYTES: usize = 32 * 1024;
const SESSION: &str = "the Mojang session server";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameSession {
    pub name: String,
    pub uuid: String,
    pub access_token: Secret,
}

#[derive(Debug, Error)]
pub enum HandoffError {
    #[error("could not read the session from the launcher: {0}")]
    Io(#[from] io::Error),
    #[error("the session from the launcher is too large")]
    TooLarge,
    #[error("the session from the launcher is not valid")]
    Invalid,
}

#[derive(Deserialize)]
struct JoinError {
    #[serde(default)]
    error: String,
}

impl GameSession {
    pub fn from_account(account: &Account) -> Self {
        Self {
            name: account.profile.name.clone(),
            uuid: account.profile.uuid.clone(),
            access_token: account.minecraft_token.clone(),
        }
    }

    pub fn is_valid(&self) -> bool {
        valid_name(&self.name) && valid_uuid(&self.uuid) && valid_token(self.access_token.expose())
    }

    pub fn write_to(&self, mut out: impl Write) -> io::Result<()> {
        let mut line = Zeroizing::new(serde_json::to_vec(self).map_err(io::Error::other)?);
        line.push(b'\n');
        out.write_all(&line)?;
        out.flush()
    }

    pub fn read_from(input: impl Read) -> Result<Self, HandoffError> {
        let mut bytes = Zeroizing::new(Vec::new());
        input
            .take(MAX_HANDOFF_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > MAX_HANDOFF_BYTES {
            return Err(HandoffError::TooLarge);
        }
        let line = bytes.split(|&b| b == b'\n').next().unwrap_or_default();
        let session: Self = serde_json::from_slice(line).map_err(|_| HandoffError::Invalid)?;
        if !session.is_valid() {
            return Err(HandoffError::Invalid);
        }
        Ok(session)
    }
}

impl Auth {
    pub fn join_server(&self, session: &GameSession, server_hash: &str) -> Result<(), AuthError> {
        let body = json!({
            "accessToken": session.access_token.expose(),
            "selectedProfile": session.uuid,
            "serverId": server_hash,
        });
        let reply = self.send(self.http().post(&self.endpoints().session_join).json(&body))?;
        match reply.status.as_u16() {
            200..=299 => Ok(()),
            401 | 403 => {
                let error = reply
                    .json::<JoinError>(SESSION)
                    .map(|e| e.error)
                    .unwrap_or_default();
                Err(match error.as_str() {
                    "InsufficientPrivilegesException" => AuthError::MultiplayerDisabled,
                    "UserBannedException" => AuthError::Banned,
                    _ => AuthError::InvalidSession,
                })
            }
            429 => Err(AuthError::RateLimited),
            status => Err(AuthError::Status {
                service: SESSION,
                status,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::microsoft::tests::auth;
    use crate::minecraft::tests::UUID;
    use crate::mock::{MockServer, json};

    fn session() -> GameSession {
        GameSession {
            name: "Notch".into(),
            uuid: UUID.into(),
            access_token: Secret::new("MC-TOKEN".into()),
        }
    }

    #[test]
    fn handoff_round_trips_through_a_pipe_and_stops_at_the_first_line() {
        let mut pipe = Vec::new();
        session().write_to(&mut pipe).unwrap();
        assert!(pipe.ends_with(b"\n"));
        pipe.extend_from_slice(b"ignored second line");
        assert_eq!(GameSession::read_from(&pipe[..]).unwrap(), session());
        assert!(!format!("{:?}", session()).contains("MC-TOKEN"));
    }

    #[test]
    fn handoff_rejects_bad_or_oversized_input() {
        let too_large = vec![b' '; MAX_HANDOFF_BYTES + 1];
        assert!(matches!(
            GameSession::read_from(&too_large[..]),
            Err(HandoffError::TooLarge)
        ));
        for text in [
            "",
            "{",
            r#"{"name":"Notch","uuid":"069a79f444e94726a5befca90e38aaf5"}"#,
            r#"{"name":"--connect","uuid":"069a79f444e94726a5befca90e38aaf5","access_token":"t"}"#,
            r#"{"name":"Notch","uuid":"not-hex","access_token":"t"}"#,
            r#"{"name":"Notch","uuid":"069a79f444e94726a5befca90e38aaf5","access_token":"has space"}"#,
            r#"{"name":"Notch","uuid":"069a79f444e94726a5befca90e38aaf5","access_token":""}"#,
            r#"{"name":"Notch","uuid":"069a79f444e94726a5befca90e38aaf5","access_token":"t","extra":1}"#,
        ] {
            assert!(
                matches!(
                    GameSession::read_from(text.as_bytes()),
                    Err(HandoffError::Invalid)
                ),
                "{text}"
            );
        }
    }

    #[test]
    fn join_posts_the_token_profile_and_hash() {
        let server = MockServer::start(|request| {
            assert_eq!(request.path, "/session/minecraft/join");
            assert_eq!(
                request.json(),
                json!({"accessToken": "MC-TOKEN", "selectedProfile": UUID, "serverId": "-7c9d5b"})
            );
            (204, Vec::new())
        });
        auth(&server).join_server(&session(), "-7c9d5b").unwrap();
        assert_eq!(server.paths(), ["POST /session/minecraft/join"]);
    }

    #[test]
    fn join_errors_are_clear() {
        for (status, body, expected) in [
            (
                403,
                json!({"error": "ForbiddenOperationException", "errorMessage": "Invalid token"}),
                AuthError::InvalidSession,
            ),
            (
                403,
                json!({"error": "InsufficientPrivilegesException"}),
                AuthError::MultiplayerDisabled,
            ),
            (
                403,
                json!({"error": "UserBannedException"}),
                AuthError::Banned,
            ),
            (401, json!({}), AuthError::InvalidSession),
            (429, json!({}), AuthError::RateLimited),
            (
                503,
                json!({}),
                AuthError::Status {
                    service: SESSION,
                    status: 503,
                },
            ),
        ] {
            let server = MockServer::start(move |_| json(status, body.clone()));
            assert_eq!(
                auth(&server).join_server(&session(), "abc").err(),
                Some(expected)
            );
        }
    }
}
