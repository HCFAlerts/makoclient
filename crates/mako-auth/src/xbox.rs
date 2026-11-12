use serde::Deserialize;
use serde_json::json;

use crate::{Auth, AuthError, Secret, XboxProblem, valid_token};

const XBOX: &str = "Xbox Live";
const MINECRAFT_PARTY: &str = "rp://api.minecraftservices.com/";

#[derive(Debug, Clone)]
pub(crate) struct XboxToken {
    pub token: Secret,
    pub user_hash: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct TokenReply {
    token: Secret,
    display_claims: Claims,
}

#[derive(Deserialize)]
struct Claims {
    xui: Vec<UserClaim>,
}

#[derive(Deserialize)]
struct UserClaim {
    uhs: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XstsError {
    x_err: u64,
}

fn token(reply: TokenReply) -> Result<XboxToken, AuthError> {
    let user_hash = reply
        .display_claims
        .xui
        .into_iter()
        .next()
        .map(|claim| claim.uhs)
        .filter(|uhs| {
            (1..=64).contains(&uhs.len()) && uhs.bytes().all(|c| c.is_ascii_alphanumeric())
        })
        .ok_or(AuthError::Unexpected(XBOX))?;
    if !valid_token(reply.token.expose()) {
        return Err(AuthError::Unexpected(XBOX));
    }
    Ok(XboxToken {
        token: reply.token,
        user_hash,
    })
}

impl Auth {
    pub(crate) fn xbox_user(&self, microsoft_access: &Secret) -> Result<XboxToken, AuthError> {
        let body = json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={}", microsoft_access.expose()),
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        });
        let reply = self.send(
            self.http()
                .post(&self.endpoints().xbox_user)
                .header("x-xbl-contract-version", "1")
                .json(&body),
        )?;
        if !reply.status.is_success() {
            return Err(AuthError::Status {
                service: XBOX,
                status: reply.status.as_u16(),
            });
        }
        token(reply.json(XBOX)?)
    }

    pub(crate) fn xsts(&self, user: &XboxToken) -> Result<XboxToken, AuthError> {
        let body = json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [user.token.expose()],
            },
            "RelyingParty": MINECRAFT_PARTY,
            "TokenType": "JWT",
        });
        let reply = self.send(
            self.http()
                .post(&self.endpoints().xsts)
                .header("x-xbl-contract-version", "1")
                .json(&body),
        )?;
        if reply.status.as_u16() == 401 {
            let error: XstsError = reply.json(XBOX)?;
            return Err(AuthError::Xbox(XboxProblem::from_code(error.x_err)));
        }
        if !reply.status.is_success() {
            return Err(AuthError::Status {
                service: XBOX,
                status: reply.status.as_u16(),
            });
        }
        token(reply.json(XBOX)?)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::microsoft::tests::auth;
    use crate::mock::{MockServer, json};

    fn token_reply(token: &str) -> (u16, Vec<u8>) {
        json(
            200,
            json!({"IssueInstant": "x", "NotAfter": "y", "Token": token, "DisplayClaims": {"xui": [{"uhs": "UHS123"}]}}),
        )
    }

    #[test]
    fn user_and_xsts_tokens_are_requested_with_the_right_bodies() {
        let server = MockServer::start(|request| match request.path.as_str() {
            "/user/authenticate" => {
                let body = request.json();
                assert_eq!(body["Properties"]["RpsTicket"], "d=MS-ACCESS");
                assert_eq!(body["RelyingParty"], "http://auth.xboxlive.com");
                token_reply("XBL")
            }
            "/xsts/authorize" => {
                let body = request.json();
                assert_eq!(body["Properties"]["UserTokens"][0], "XBL");
                assert_eq!(body["Properties"]["SandboxId"], "RETAIL");
                assert_eq!(body["RelyingParty"], "rp://api.minecraftservices.com/");
                token_reply("XSTS")
            }
            other => panic!("unexpected {other}"),
        });
        let auth = auth(&server);
        let user = auth.xbox_user(&Secret::new("MS-ACCESS".into())).unwrap();
        assert_eq!(
            (user.token.expose(), user.user_hash.as_str()),
            ("XBL", "UHS123")
        );
        let xsts = auth.xsts(&user).unwrap();
        assert_eq!(xsts.token.expose(), "XSTS");
    }

    #[test]
    fn xsts_error_codes_become_clear_problems() {
        for (code, problem) in [
            (2148916233u64, XboxProblem::NoProfile),
            (2148916235, XboxProblem::Region),
            (2148916236, XboxProblem::AdultVerification),
            (2148916237, XboxProblem::AdultVerification),
            (2148916238, XboxProblem::ChildAccount),
            (2148916227, XboxProblem::Banned),
            (2148916229, XboxProblem::Restricted),
            (2148916234, XboxProblem::TermsNotAccepted),
            (42, XboxProblem::Other(42)),
        ] {
            let server = MockServer::start(move |_| {
                json(
                    401,
                    json!({"Identity": "0", "XErr": code, "Message": "", "Redirect": "https://start.ui.xboxlive.com/CreateAccount"}),
                )
            });
            let user = XboxToken {
                token: Secret::new("XBL".into()),
                user_hash: "UHS".into(),
            };
            let error = auth(&server).xsts(&user).err();
            assert_eq!(error, Some(AuthError::Xbox(problem)));
            assert!(!error.map(|e| e.to_string()).unwrap_or_default().is_empty());
        }
    }

    #[test]
    fn missing_user_hash_or_bad_status_is_rejected() {
        let server = MockServer::start(|request| match request.path.as_str() {
            "/user/authenticate" => {
                json(200, json!({"Token": "XBL", "DisplayClaims": {"xui": []}}))
            }
            _ => json(500, json!({})),
        });
        let auth = auth(&server);
        assert_eq!(
            auth.xbox_user(&Secret::new("MS".into())).err(),
            Some(AuthError::Unexpected(XBOX))
        );
        let user = XboxToken {
            token: Secret::new("XBL".into()),
            user_hash: "UHS".into(),
        };
        assert_eq!(
            auth.xsts(&user).err(),
            Some(AuthError::Status {
                service: XBOX,
                status: 500
            })
        );
    }
}
