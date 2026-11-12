use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::{Auth, AuthError, BrowserSignIn, Secret, valid_token};

pub const SCOPE: &str = "XboxLive.signin offline_access";
const SERVICE: &str = "Microsoft sign-in";
const SLOW_DOWN: Duration = Duration::from_secs(5);
const MAX_INTERVAL: Duration = Duration::from_secs(60);
const MAX_LIFETIME: Duration = Duration::from_secs(30 * 60);
const WAIT_STEP: Duration = Duration::from_millis(200);

#[derive(Debug, Clone)]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: Duration,
    pub interval: Duration,
    device_code: Secret,
}

#[derive(Debug, Clone)]
pub struct MicrosoftTokens {
    pub access_token: Secret,
    pub refresh_token: Secret,
}

#[derive(Debug, Clone)]
pub enum Poll {
    Pending,
    SlowDown,
    Done(MicrosoftTokens),
}

#[derive(Deserialize)]
struct DeviceCodeReply {
    device_code: Secret,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    interval: Option<u64>,
}

#[derive(Deserialize)]
struct TokenReply {
    access_token: Secret,
    refresh_token: Secret,
}

#[derive(Deserialize)]
struct ErrorReply {
    error: String,
}

fn readable(text: &str, max: usize) -> bool {
    (1..=max).contains(&text.len()) && text.chars().all(|c| !c.is_control())
}

impl Auth {
    pub fn finish_browser_sign_in(
        &self,
        client_id: &str,
        sign_in: BrowserSignIn,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<MicrosoftTokens, AuthError> {
        let code = sign_in.wait(cancelled)?;
        if cancelled() {
            return Err(AuthError::Cancelled);
        }
        let url = format!("{}/token", self.endpoints().microsoft);
        let reply = self.send(self.http().post(url).form(&[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("code", code.expose()),
            ("redirect_uri", sign_in.redirect_uri()),
            ("code_verifier", sign_in.verifier()),
            ("scope", SCOPE),
        ]))?;
        if reply.status.is_success() {
            return tokens(&reply.json(SERVICE)?);
        }
        Err(AuthError::BrowserUnavailable)
    }

    pub fn start_device_code(&self, client_id: &str) -> Result<DeviceCode, AuthError> {
        let url = format!("{}/devicecode", self.endpoints().microsoft);
        let reply = self.send(
            self.http()
                .post(url)
                .form(&[("client_id", client_id), ("scope", SCOPE)]),
        )?;
        if !reply.status.is_success() {
            return Err(AuthError::Status {
                service: SERVICE,
                status: reply.status.as_u16(),
            });
        }
        let code: DeviceCodeReply = reply.json(SERVICE)?;
        if !readable(&code.user_code, 32)
            || !readable(&code.verification_uri, 256)
            || !valid_token(code.device_code.expose())
        {
            return Err(AuthError::Unexpected(SERVICE));
        }
        Ok(DeviceCode {
            user_code: code.user_code,
            verification_uri: code.verification_uri,
            expires_in: Duration::from_secs(code.expires_in).min(MAX_LIFETIME),
            interval: Duration::from_secs(code.interval.unwrap_or(5)).min(MAX_INTERVAL),
            device_code: code.device_code,
        })
    }

    pub fn poll_device_code(&self, client_id: &str, code: &DeviceCode) -> Result<Poll, AuthError> {
        let url = format!("{}/token", self.endpoints().microsoft);
        let reply = self.send(self.http().post(url).form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", client_id),
            ("device_code", code.device_code.expose()),
        ]))?;
        if reply.status.is_success() {
            return tokens(&reply.json(SERVICE)?).map(Poll::Done);
        }
        match reply.json::<ErrorReply>(SERVICE)?.error.as_str() {
            "authorization_pending" => Ok(Poll::Pending),
            "slow_down" => Ok(Poll::SlowDown),
            "authorization_declined" => Err(AuthError::Declined),
            "expired_token" | "bad_verification_code" => Err(AuthError::CodeExpired),
            _ => Err(AuthError::Status {
                service: SERVICE,
                status: reply.status.as_u16(),
            }),
        }
    }

    pub fn wait_for_device_code(
        &self,
        client_id: &str,
        code: &DeviceCode,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<MicrosoftTokens, AuthError> {
        let deadline = Instant::now() + code.expires_in;
        let mut interval = code.interval;
        loop {
            let wake = Instant::now() + interval;
            while Instant::now() < wake {
                if cancelled() {
                    return Err(AuthError::Cancelled);
                }
                std::thread::sleep(WAIT_STEP.min(wake.saturating_duration_since(Instant::now())));
            }
            if cancelled() {
                return Err(AuthError::Cancelled);
            }
            if Instant::now() >= deadline {
                return Err(AuthError::CodeExpired);
            }
            match self.poll_device_code(client_id, code)? {
                Poll::Done(tokens) => return Ok(tokens),
                Poll::Pending => {}
                Poll::SlowDown => interval = (interval + SLOW_DOWN).min(MAX_INTERVAL),
            }
        }
    }

    pub fn refresh_microsoft(
        &self,
        client_id: &str,
        refresh_token: &Secret,
    ) -> Result<MicrosoftTokens, AuthError> {
        let url = format!("{}/token", self.endpoints().microsoft);
        let reply = self.send(self.http().post(url).form(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh_token.expose()),
            ("scope", SCOPE),
        ]))?;
        if reply.status.is_success() {
            return tokens(&reply.json(SERVICE)?);
        }
        match reply.json::<ErrorReply>(SERVICE).map(|e| e.error) {
            Ok(error) if error == "invalid_grant" || error == "interaction_required" => {
                Err(AuthError::SignInExpired)
            }
            _ => Err(AuthError::Status {
                service: SERVICE,
                status: reply.status.as_u16(),
            }),
        }
    }
}

fn tokens(reply: &TokenReply) -> Result<MicrosoftTokens, AuthError> {
    if !valid_token(reply.access_token.expose()) || !valid_token(reply.refresh_token.expose()) {
        return Err(AuthError::Unexpected(SERVICE));
    }
    Ok(MicrosoftTokens {
        access_token: reply.access_token.clone(),
        refresh_token: reply.refresh_token.clone(),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde_json::json;

    use super::*;
    use crate::Endpoints;
    use crate::mock::{MockServer, json};

    pub const CLIENT: &str = "da60a994-91b6-429f-b875-ae0dbd7a5baa";

    pub fn auth(server: &MockServer) -> Auth {
        Auth::new(Endpoints::local(&server.base)).unwrap()
    }

    fn device_reply(interval: u64) -> (u16, Vec<u8>) {
        json(
            200,
            json!({
                "device_code": "DEVICE-CODE",
                "user_code": "ABCD-1234",
                "verification_uri": "https://www.microsoft.com/link",
                "expires_in": 900,
                "interval": interval,
                "message": "ignored"
            }),
        )
    }

    #[test]
    fn device_code_flow_waits_until_the_player_confirms() {
        let polls = Arc::new(AtomicUsize::new(0));
        let counter = polls.clone();
        let server = MockServer::start(move |request| match request.path.as_str() {
            "/oauth2/v2.0/devicecode" => {
                assert_eq!(request.form("client_id").as_deref(), Some(CLIENT));
                assert_eq!(request.form("scope").as_deref(), Some(SCOPE));
                device_reply(0)
            }
            "/oauth2/v2.0/token" => {
                assert_eq!(
                    request.form("grant_type").as_deref(),
                    Some("urn:ietf:params:oauth:grant-type:device_code")
                );
                assert_eq!(request.form("device_code").as_deref(), Some("DEVICE-CODE"));
                if counter.fetch_add(1, Ordering::SeqCst) < 2 {
                    json(400, json!({"error": "authorization_pending"}))
                } else {
                    json(
                        200,
                        json!({"access_token": "MS-ACCESS", "refresh_token": "MS-REFRESH", "expires_in": 3600}),
                    )
                }
            }
            other => panic!("unexpected {other}"),
        });
        let auth = auth(&server);
        let code = auth.start_device_code(CLIENT).unwrap();
        assert_eq!(code.user_code, "ABCD-1234");
        assert_eq!(code.verification_uri, "https://www.microsoft.com/link");
        assert!(!format!("{code:?}").contains("DEVICE-CODE"));
        let tokens = auth.wait_for_device_code(CLIENT, &code, &|| false).unwrap();
        assert_eq!(tokens.access_token.expose(), "MS-ACCESS");
        assert_eq!(tokens.refresh_token.expose(), "MS-REFRESH");
        assert_eq!(polls.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn device_code_errors_end_the_sign_in() {
        for (error, expected) in [
            ("authorization_declined", AuthError::Declined),
            ("expired_token", AuthError::CodeExpired),
            ("bad_verification_code", AuthError::CodeExpired),
        ] {
            let server = MockServer::start(move |request| match request.path.as_str() {
                "/oauth2/v2.0/devicecode" => device_reply(0),
                _ => json(400, json!({"error": error})),
            });
            let auth = auth(&server);
            let code = auth.start_device_code(CLIENT).unwrap();
            assert_eq!(
                auth.wait_for_device_code(CLIENT, &code, &|| false).err(),
                Some(expected)
            );
        }
        let server = MockServer::start(|request| match request.path.as_str() {
            "/oauth2/v2.0/devicecode" => device_reply(0),
            _ => json(400, json!({"error": "slow_down"})),
        });
        let auth = auth(&server);
        let code = auth.start_device_code(CLIENT).unwrap();
        assert!(matches!(
            auth.poll_device_code(CLIENT, &code),
            Ok(Poll::SlowDown)
        ));
        assert_eq!(
            auth.wait_for_device_code(CLIENT, &code, &|| true).err(),
            Some(AuthError::Cancelled)
        );
    }

    #[test]
    fn broken_device_code_replies_are_rejected() {
        for reply in [
            json(200, json!({"user_code": "A"})),
            json(
                200,
                json!({"device_code": "x", "user_code": "", "verification_uri": "https://x", "expires_in": 5}),
            ),
            json(
                200,
                json!({"device_code": "x y", "user_code": "A", "verification_uri": "https://x", "expires_in": 5}),
            ),
            (200, b"not json".to_vec()),
            (200, vec![b' '; 300 * 1024]),
        ] {
            let server = MockServer::start(move |_| reply.clone());
            assert!(matches!(
                auth(&server).start_device_code(CLIENT),
                Err(AuthError::Unexpected(_))
            ));
        }
        let server = MockServer::start(|_| json(400, json!({"error": "invalid_client"})));
        assert_eq!(
            auth(&server).start_device_code(CLIENT).err(),
            Some(AuthError::Status {
                service: SERVICE,
                status: 400
            })
        );
    }

    #[test]
    fn refresh_rotates_tokens_and_reports_an_expired_grant() {
        let server = MockServer::start(|request| {
            assert_eq!(request.form("grant_type").as_deref(), Some("refresh_token"));
            assert_eq!(request.form("scope").as_deref(), Some(SCOPE));
            if request.form("refresh_token").as_deref() == Some("OLD") {
                json(
                    200,
                    json!({"access_token": "NEW-ACCESS", "refresh_token": "NEW-REFRESH"}),
                )
            } else {
                json(400, json!({"error": "invalid_grant"}))
            }
        });
        let auth = auth(&server);
        let tokens = auth
            .refresh_microsoft(CLIENT, &Secret::new("OLD".into()))
            .unwrap();
        assert_eq!(tokens.refresh_token.expose(), "NEW-REFRESH");
        assert_eq!(
            auth.refresh_microsoft(CLIENT, &Secret::new("GONE".into()))
                .err(),
            Some(AuthError::SignInExpired)
        );
    }

    #[test]
    fn unreachable_server_is_reported_as_offline() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let auth = Auth::new(Endpoints::local(&base)).unwrap();
        assert_eq!(
            auth.start_device_code(CLIENT).err(),
            Some(AuthError::Offline)
        );
    }
}
