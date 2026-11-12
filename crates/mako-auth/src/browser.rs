use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Url;
use sha2::{Digest, Sha256};

use crate::{Auth, AuthError, SCOPE, Secret, valid_token};

const CALLBACK_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(1);
const WAIT_STEP: Duration = Duration::from_millis(100);
const MAX_REQUEST_BYTES: usize = 16 * 1024;

pub struct BrowserSignIn {
    listener: TcpListener,
    authorization: Url,
    redirect: Url,
    state: Secret,
    verifier: Secret,
}

fn random_secret() -> Result<Secret, AuthError> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| AuthError::BrowserUnavailable)?;
    Ok(Secret::new(URL_SAFE_NO_PAD.encode(bytes)))
}

impl Auth {
    pub fn start_browser_sign_in(&self, client_id: &str) -> Result<BrowserSignIn, AuthError> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|_| AuthError::BrowserUnavailable)?;
        listener
            .set_nonblocking(true)
            .map_err(|_| AuthError::BrowserUnavailable)?;
        let port = listener
            .local_addr()
            .map_err(|_| AuthError::BrowserUnavailable)?
            .port();
        let redirect = Url::parse(&format!("http://localhost:{port}/"))
            .map_err(|_| AuthError::BrowserUnavailable)?;
        let state = random_secret()?;
        let verifier = random_secret()?;
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.expose()));
        let mut authorization = Url::parse(&format!("{}/authorize", self.endpoints().microsoft))
            .map_err(|_| AuthError::BrowserUnavailable)?;
        authorization.query_pairs_mut().extend_pairs([
            ("client_id", client_id),
            ("response_type", "code"),
            ("response_mode", "query"),
            ("prompt", "select_account"),
            ("redirect_uri", redirect.as_str()),
            ("scope", SCOPE),
            ("state", state.expose()),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
        ]);
        Ok(BrowserSignIn {
            listener,
            authorization,
            redirect,
            state,
            verifier,
        })
    }
}

impl BrowserSignIn {
    pub fn authorization_url(&self) -> &Url {
        &self.authorization
    }

    pub(crate) fn redirect_uri(&self) -> &str {
        self.redirect.as_str()
    }

    pub(crate) fn verifier(&self) -> &str {
        self.verifier.expose()
    }

    fn callback(&self, request: &str) -> Option<Result<Secret, AuthError>> {
        let mut parts = request.split_ascii_whitespace();
        if parts.next()? != "GET" {
            return None;
        }
        let target = parts.next()?;
        if !target.starts_with("/?") {
            return None;
        }
        let callback = self.redirect.join(target).ok()?;
        let mut state = None;
        let mut code = None;
        let mut error = None;
        for (name, value) in callback.query_pairs() {
            let slot = match name.as_ref() {
                "state" => &mut state,
                "code" => &mut code,
                "error" => &mut error,
                _ => continue,
            };
            if slot.replace(value).is_some() {
                return None;
            }
        }
        if state.as_deref() != Some(self.state.expose()) {
            return None;
        }
        match (code, error) {
            (Some(code), None) if valid_token(&code) => Some(Ok(Secret::new(code.into_owned()))),
            (None, Some(error)) if error == "access_denied" => Some(Err(AuthError::Declined)),
            (None, Some(_)) => Some(Err(AuthError::BrowserUnavailable)),
            _ => None,
        }
    }

    pub(crate) fn wait(&self, cancelled: &dyn Fn() -> bool) -> Result<Secret, AuthError> {
        let deadline = Instant::now() + CALLBACK_TIMEOUT;
        while Instant::now() < deadline {
            if cancelled() {
                return Err(AuthError::Cancelled);
            }
            match self.listener.accept() {
                Ok((mut stream, _)) => {
                    let callback = request_line(&mut stream).and_then(|line| self.callback(&line));
                    respond(&mut stream, callback.is_some());
                    if let Some(result) = callback {
                        return result;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(WAIT_STEP);
                }
                Err(_) => return Err(AuthError::BrowserUnavailable),
            }
        }
        Err(AuthError::BrowserExpired)
    }
}

fn request_line(stream: &mut TcpStream) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(REQUEST_TIMEOUT)).ok()?;
    let deadline = Instant::now() + REQUEST_TIMEOUT;
    let mut request = Vec::new();
    let mut chunk = [0; 1024];
    while request.len() < MAX_REQUEST_BYTES && Instant::now() < deadline {
        let size = stream.read(&mut chunk).ok()?;
        if size == 0 {
            break;
        }
        request.extend_from_slice(&chunk[..size]);
        if request.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
            let end = request.iter().position(|byte| *byte == b'\n')?;
            return String::from_utf8(request[..end].to_vec()).ok();
        }
    }
    None
}

fn respond(stream: &mut TcpStream, accepted: bool) {
    let (status, body) = if accepted {
        (
            "200 OK",
            "<!doctype html><title>Mako Client</title><h1>Return to Mako Client</h1><p>Check the launcher to finish signing in. You can close this tab.</p>",
        )
    } else {
        (
            "400 Bad Request",
            "This sign-in request did not match Mako Client.",
        )
    };
    let _ = stream.set_write_timeout(Some(REQUEST_TIMEOUT));
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Security-Policy: default-src 'none'\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Endpoints;
    use crate::mock::{MockServer, json};

    fn request(port: u16, target: &str) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        write!(
            stream,
            "GET {target} HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    #[test]
    fn browser_flow_rejects_wrong_state_and_exchanges_the_pkce_code() {
        let server = MockServer::start(|request| {
            assert_eq!(request.path, "/oauth2/v2.0/token");
            assert_eq!(
                request.form("grant_type").as_deref(),
                Some("authorization_code")
            );
            assert_eq!(request.form("code").as_deref(), Some("VALID-CODE"));
            json(
                200,
                serde_json::json!({"access_token":"ACCESS","refresh_token":"REFRESH"}),
            )
        });
        let auth = Auth::new(Endpoints::local(&server.base)).unwrap();
        let sign_in = auth.start_browser_sign_in("test-client").unwrap();
        let params: std::collections::HashMap<_, _> = sign_in
            .authorization_url()
            .query_pairs()
            .into_owned()
            .collect();
        let port = sign_in.redirect.port().unwrap();
        assert_eq!(params["redirect_uri"], format!("http://localhost:{port}/"));
        assert_eq!(params["code_challenge_method"], "S256");
        assert!(!params.contains_key("code_verifier"));
        let target = format!("/?code=VALID-CODE&state={}", params["state"]);
        std::thread::scope(|threads| {
            threads.spawn(|| {
                assert!(request(port, "/?code=BAD&state=incorrect").starts_with("HTTP/1.1 400"));
                assert!(request(port, &target).contains("Return to Mako Client"));
            });
            let tokens = auth
                .finish_browser_sign_in("test-client", sign_in, &|| false)
                .unwrap();
            assert_eq!(tokens.refresh_token.expose(), "REFRESH");
        });
        let requests = server.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        let verifier = requests[0].form("code_verifier").unwrap();
        assert_eq!(
            URL_SAFE_NO_PAD.encode(Sha256::digest(verifier)),
            params["code_challenge"]
        );
        assert_eq!(
            requests[0].form("redirect_uri").as_deref(),
            Some(params["redirect_uri"].as_str())
        );
    }

    #[test]
    fn browser_wait_can_be_cancelled_without_a_callback() {
        let auth = Auth::new(Endpoints::default()).unwrap();
        let sign_in = auth.start_browser_sign_in("test-client").unwrap();
        assert_eq!(sign_in.wait(&|| true).err(), Some(AuthError::Cancelled));
    }
}
