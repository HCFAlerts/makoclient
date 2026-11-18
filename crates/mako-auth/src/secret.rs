use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use zeroize::Zeroizing;

#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    pub fn new(value: String) -> Self {
        Self(Zeroizing::new(value))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}

impl Serialize for Secret {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_never_shows_the_value() {
        let secret = Secret::new("eyJ.token.value".into());
        assert_eq!(format!("{secret:?}"), "Secret(<redacted>)");
        assert_eq!(secret.expose(), "eyJ.token.value");
        assert_eq!(
            serde_json::from_str::<Secret>("\"abc\"").unwrap().expose(),
            "abc"
        );
    }

    #[test]
    fn every_token_type_hides_its_value_in_debug_output() {
        use std::time::Instant;

        use crate::{Account, GameSession, MicrosoftTokens, Profile, xbox::XboxToken};

        let value = "SECRET-TOKEN-VALUE";
        let outputs = [
            format!(
                "{:?} {:#?}",
                Secret::new(value.into()),
                Secret::new(value.into())
            ),
            format!(
                "{:?}",
                MicrosoftTokens {
                    access_token: Secret::new(value.into()),
                    refresh_token: Secret::new(value.into()),
                }
            ),
            format!(
                "{:?}",
                GameSession {
                    name: "Steve".into(),
                    uuid: "069a79f444e94726a5befca90e38aaf5".into(),
                    access_token: Secret::new(value.into()),
                }
            ),
            format!(
                "{:?}",
                Account {
                    profile: Profile {
                        uuid: "069a79f444e94726a5befca90e38aaf5".into(),
                        name: "Steve".into(),
                        skin_url: None,
                    },
                    minecraft_token: Secret::new(value.into()),
                    expires_at: Instant::now(),
                    refresh_token: Secret::new(value.into()),
                }
            ),
            format!(
                "{:?}",
                XboxToken {
                    token: Secret::new(value.into()),
                    user_hash: "uhs".into(),
                }
            ),
        ];
        for output in outputs {
            assert!(!output.contains(value), "{output}");
            assert!(output.contains("redacted"), "{output}");
        }
    }
}
