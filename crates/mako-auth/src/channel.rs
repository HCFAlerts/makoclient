use std::io::{self, BufRead, Read, Write};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{GameSession, HandoffError, MAX_HANDOFF_BYTES, valid_name, valid_uuid};

pub const MAX_LISTED_ACCOUNTS: usize = 8;
pub const LINK_ENV: &str = "MAKO_ACCOUNT_LINK";
pub const READY_LINE: &[u8] = b"mako-account-link/1 ready\n";
const MAX_MESSAGE_CHARS: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountInfo {
    pub uuid: String,
    pub name: String,
    pub active: bool,
}

impl AccountInfo {
    fn is_valid(&self) -> bool {
        valid_uuid(&self.uuid) && valid_name(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "request", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Accounts { id: u32 },
    Switch { id: u32, uuid: String },
}

impl Request {
    pub fn id(&self) -> u32 {
        match self {
            Self::Accounts { id } | Self::Switch { id, .. } => *id,
        }
    }

    fn is_valid(&self) -> bool {
        match self {
            Self::Accounts { .. } => true,
            Self::Switch { uuid, .. } => valid_uuid(uuid),
        }
    }

    pub fn write_to(&self, out: impl Write) -> io::Result<()> {
        write_line(out, self)
    }

    pub fn parse(line: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(trim_line(line))
            .ok()
            .filter(Self::is_valid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reply {
    Accounts { id: u32, accounts: Vec<AccountInfo> },
    Session { id: u32, session: GameSession },
    Failed { id: u32, message: String },
}

impl Reply {
    pub fn id(&self) -> u32 {
        match self {
            Self::Accounts { id, .. } | Self::Session { id, .. } | Self::Failed { id, .. } => *id,
        }
    }

    pub fn failed(id: u32, message: &str) -> Self {
        Self::Failed {
            id,
            message: message.chars().take(MAX_MESSAGE_CHARS).collect(),
        }
    }

    fn is_valid(&self) -> bool {
        match self {
            Self::Accounts { accounts, .. } => {
                accounts.len() <= MAX_LISTED_ACCOUNTS && accounts.iter().all(AccountInfo::is_valid)
            }
            Self::Session { session, .. } => session.is_valid(),
            Self::Failed { message, .. } => {
                message.chars().count() <= MAX_MESSAGE_CHARS
                    && !message.chars().any(char::is_control)
            }
        }
    }

    pub fn write_to(&self, out: impl Write) -> io::Result<()> {
        write_line(out, self)
    }

    pub fn read_from(input: &mut impl BufRead) -> Result<Option<Self>, HandoffError> {
        let Some(bytes) = next_line(input)? else {
            return Ok(None);
        };
        let reply: Self =
            serde_json::from_slice(trim_line(&bytes)).map_err(|_| HandoffError::Invalid)?;
        if !reply.is_valid() {
            return Err(HandoffError::Invalid);
        }
        Ok(Some(reply))
    }
}

fn trim_line(line: &[u8]) -> &[u8] {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    line.strip_suffix(b"\r").unwrap_or(line)
}

pub fn write_ready(mut out: impl Write) -> io::Result<()> {
    out.write_all(READY_LINE)?;
    out.flush()
}

fn write_line(mut out: impl Write, value: &impl Serialize) -> io::Result<()> {
    let mut line = Zeroizing::new(serde_json::to_vec(value).map_err(io::Error::other)?);
    line.push(b'\n');
    out.write_all(&line)?;
    out.flush()
}

pub(crate) fn next_line(
    input: &mut impl BufRead,
) -> Result<Option<Zeroizing<Vec<u8>>>, HandoffError> {
    let mut bytes = Zeroizing::new(Vec::new());
    let read = input
        .take(MAX_HANDOFF_BYTES as u64 + 1)
        .read_until(b'\n', &mut bytes)?;
    if read == 0 {
        return Ok(None);
    }
    if bytes.len() > MAX_HANDOFF_BYTES {
        return Err(HandoffError::TooLarge);
    }
    Ok(Some(bytes))
}

#[cfg(test)]
mod tests {
    use std::io::BufReader;

    use super::*;
    use crate::Secret;

    const UUID: &str = "069a79f444e94726a5befca90e38aaf5";
    const TOKEN: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJlMTIz";

    fn session() -> GameSession {
        GameSession {
            name: "Notch".into(),
            uuid: UUID.into(),
            access_token: Secret::new(TOKEN.into()),
        }
    }

    #[test]
    fn requests_round_trip_and_bad_ones_are_ignored() {
        for request in [
            Request::Accounts { id: 1 },
            Request::Switch {
                id: 2,
                uuid: UUID.into(),
            },
        ] {
            let mut line = Vec::new();
            request.write_to(&mut line).unwrap();
            assert!(line.ends_with(b"\n"));
            assert_eq!(Request::parse(&line), Some(request));
        }
        assert_eq!(
            String::from_utf8({
                let mut line = Vec::new();
                Request::Switch {
                    id: 7,
                    uuid: UUID.into(),
                }
                .write_to(&mut line)
                .unwrap();
                line
            })
            .unwrap(),
            format!("{{\"request\":\"switch\",\"id\":7,\"uuid\":\"{UUID}\"}}\n")
        );
        for line in [
            "",
            "smoke ok: 10 frames",
            "{",
            r#"{"request":"switch","id":1,"uuid":"../x"}"#,
            r#"{"request":"switch","id":1}"#,
            r#"{"request":"accounts","id":1,"extra":true}"#,
            r#"{"request":"token","id":1}"#,
        ] {
            assert_eq!(Request::parse(line.as_bytes()), None, "{line}");
        }
    }

    #[test]
    fn replies_round_trip_one_line_at_a_time() {
        let replies = [
            Reply::Accounts {
                id: 1,
                accounts: vec![
                    AccountInfo {
                        uuid: UUID.into(),
                        name: "Notch".into(),
                        active: true,
                    },
                    AccountInfo {
                        uuid: "853c80ef3c3749fdaa49938b674adae6".into(),
                        name: "jeb_".into(),
                        active: false,
                    },
                ],
            },
            Reply::Session {
                id: 2,
                session: session(),
            },
            Reply::failed(3, "Sign in again in the launcher."),
        ];
        let mut pipe = Vec::new();
        for reply in &replies {
            reply.write_to(&mut pipe).unwrap();
        }
        let mut input = BufReader::new(&pipe[..]);
        for reply in replies {
            assert_eq!(Reply::read_from(&mut input).unwrap(), Some(reply));
        }
        assert_eq!(Reply::read_from(&mut input).unwrap(), None);
    }

    #[test]
    fn invalid_or_oversized_replies_are_refused() {
        let too_many = Reply::Accounts {
            id: 1,
            accounts: (0..=MAX_LISTED_ACCOUNTS)
                .map(|i| AccountInfo {
                    uuid: format!("{i:032x}"),
                    name: "Steve".into(),
                    active: false,
                })
                .collect(),
        };
        let mut line = Vec::new();
        too_many.write_to(&mut line).unwrap();
        for text in [
            String::from_utf8(line).unwrap(),
            "{\n".into(),
            r#"{"reply":"session","id":1,"session":{"name":"Notch","uuid":"069a79f444e94726a5befca90e38aaf5","access_token":"has space"}}"#.into(),
            r#"{"reply":"accounts","id":1,"accounts":[{"uuid":"x","name":"Steve","active":true}]}"#.into(),
            r#"{"reply":"failed","id":1,"message":"line\u0007"}"#.into(),
            r#"{"reply":"failed","id":1,"message":"x","extra":1}"#.into(),
        ] {
            assert!(
                matches!(
                    Reply::read_from(&mut text.as_bytes()),
                    Err(HandoffError::Invalid)
                ),
                "{text}"
            );
        }
        let huge = vec![b' '; MAX_HANDOFF_BYTES + 1];
        assert!(matches!(
            Reply::read_from(&mut &huge[..]),
            Err(HandoffError::TooLarge)
        ));
        assert_eq!(Reply::failed(1, &"x".repeat(1000)).id(), 1);
        let Reply::Failed { message, .. } = Reply::failed(1, &"x".repeat(1000)) else {
            unreachable!()
        };
        assert_eq!(message.len(), MAX_MESSAGE_CHARS);
    }

    #[test]
    fn debug_output_of_channel_types_hides_the_token() {
        let reply = Reply::Session {
            id: 4,
            session: session(),
        };
        for output in [format!("{reply:?}"), format!("{reply:#?}")] {
            assert!(!output.contains(TOKEN), "{output}");
            assert!(output.contains("redacted"), "{output}");
        }
        for error in [
            HandoffError::Invalid,
            HandoffError::TooLarge,
            HandoffError::Io(io::Error::other("closed")),
        ] {
            assert!(!format!("{error} {error:?}").contains(TOKEN));
        }
    }
}
