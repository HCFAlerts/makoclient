use std::io::Read;
use std::time::Duration;

use mako_render::Screenshot;
use reqwest::StatusCode;
use reqwest::header::CONTENT_TYPE;
use serde::Deserialize;

use crate::links;

pub const UPLOAD_URL: Option<&str> = None;

pub fn is_configured() -> bool {
    UPLOAD_URL.is_some()
}

const MAX_PNG: usize = 8 * 1024 * 1024;
const MAX_REPLY: u64 = 4096;

#[derive(Deserialize)]
struct Reply {
    url: String,
}

pub fn publish(shot: &Screenshot) -> Result<String, String> {
    let png = crate::screenshot::png_bytes(shot).map_err(|error| {
        log::warn!("cannot encode the screenshot: {error:#}");
        "Cannot prepare the picture".to_owned()
    })?;
    let Some(endpoint) = UPLOAD_URL else {
        return Err("Coming soon".to_owned());
    };
    upload(endpoint, png)
}

pub fn upload(endpoint: &str, png: Vec<u8>) -> Result<String, String> {
    if png.len() > MAX_PNG {
        return Err("The picture is too large".into());
    }
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| {
            log::warn!("cannot start the screenshot upload: {error}");
            "Cannot start the upload".to_owned()
        })?;
    let response = client
        .post(endpoint)
        .header(CONTENT_TYPE, "image/png")
        .body(png)
        .send()
        .map_err(|error| {
            log::warn!("screenshot upload failed: {error}");
            "Cannot reach the server".to_owned()
        })?;
    let status = response.status();
    if !status.is_success() {
        log::warn!("screenshot upload refused: HTTP {status}");
        return Err(match status {
            StatusCode::TOO_MANY_REQUESTS => "Too many uploads, wait".into(),
            StatusCode::PAYLOAD_TOO_LARGE => "The picture is too large".into(),
            other => format!("Upload failed (HTTP {})", other.as_u16()),
        });
    }
    let mut body = Vec::new();
    response
        .take(MAX_REPLY + 1)
        .read_to_end(&mut body)
        .map_err(|error| {
            log::warn!("cannot read the upload reply: {error}");
            "The upload was interrupted".to_owned()
        })?;
    if body.len() as u64 > MAX_REPLY {
        return Err("Invalid server reply".into());
    }
    let reply: Reply =
        serde_json::from_slice(&body).map_err(|_| "Invalid server reply".to_owned())?;
    if !links::is_allowed(&reply.url) {
        return Err("Invalid server reply".into());
    }
    Ok(reply.url)
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread::JoinHandle;

    use super::*;

    fn test_png() -> Vec<u8> {
        let shot = Screenshot {
            width: 2,
            height: 1,
            rgba: vec![255, 0, 0, 255, 0, 255, 0, 255],
        };
        crate::screenshot::png_bytes(&shot).unwrap()
    }

    fn read_request(stream: &mut TcpStream) -> Vec<u8> {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut data = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            let count = stream.read(&mut buffer).unwrap_or(0);
            if count == 0 {
                break;
            }
            data.extend_from_slice(&buffer[..count]);
            if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&data[..end]).to_ascii_lowercase();
                let length = head
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length:"))
                    .and_then(|value| value.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                if data.len() >= end + 4 + length {
                    break;
                }
            }
        }
        data
    }

    fn serve(status: &str, body: String) -> (String, JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/upload", listener.local_addr().unwrap());
        let status = status.to_owned();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let request = read_request(&mut stream);
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(reply.as_bytes());
            let _ = stream.flush();
            request
        });
        (endpoint, handle)
    }

    #[test]
    fn a_png_is_posted_with_no_extra_identifying_headers_and_the_link_is_returned() {
        let png = test_png();
        let (endpoint, server) = serve(
            "201 Created",
            r#"{"url":"http://127.0.0.1:1/abcdefghijklmnopqrstuv","expires_in":86400}"#.into(),
        );
        let link = upload(&endpoint, png.clone()).unwrap();
        assert_eq!(link, "http://127.0.0.1:1/abcdefghijklmnopqrstuv");
        let request = server.join().unwrap();
        let end = request.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&request[..end]).to_ascii_lowercase();
        assert!(head.starts_with("post /upload http/1.1"));
        assert!(head.contains("content-type: image/png"));
        for forbidden in ["cookie", "authorization", "referer", "x-"] {
            assert!(
                !head.lines().skip(1).any(|line| line.starts_with(forbidden)),
                "unexpected header {forbidden}"
            );
        }
        assert_eq!(&request[end + 4..], png.as_slice());
        assert_eq!(&request[end + 4..end + 8], b"\x89PNG");
    }

    #[test]
    fn server_errors_become_short_messages() {
        let (endpoint, server) = serve(
            "429 Too Many Requests",
            r#"{"error":"rate_limited"}"#.into(),
        );
        assert_eq!(
            upload(&endpoint, test_png()),
            Err("Too many uploads, wait".into())
        );
        let _ = server.join();
        let (endpoint, server) = serve("413 Payload Too Large", String::new());
        assert_eq!(
            upload(&endpoint, test_png()),
            Err("The picture is too large".into())
        );
        let _ = server.join();
        let (endpoint, server) = serve("500 Internal Server Error", String::new());
        assert_eq!(
            upload(&endpoint, test_png()),
            Err("Upload failed (HTTP 500)".into())
        );
        let _ = server.join();
    }

    #[test]
    fn invalid_replies_are_refused() {
        for body in [
            "not json".to_owned(),
            r#"{"url":"javascript:alert(1)"}"#.to_owned(),
            r#"{"url":"https://a b"}"#.to_owned(),
            r#"{"other":1}"#.to_owned(),
            format!(r#"{{"url":"https://x.test/{}"}}"#, "a".repeat(5000)),
        ] {
            let (endpoint, server) = serve("200 OK", body);
            assert_eq!(
                upload(&endpoint, test_png()),
                Err("Invalid server reply".into())
            );
            let _ = server.join();
        }
    }

    #[test]
    fn a_redirect_is_not_followed() {
        let (endpoint, server) = serve("302 Found", String::new());
        assert_eq!(
            upload(&endpoint, test_png()),
            Err("Upload failed (HTTP 302)".into())
        );
        let _ = server.join();
    }

    #[test]
    fn an_unreachable_server_gives_a_short_error() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/upload", listener.local_addr().unwrap());
        drop(listener);
        assert_eq!(
            upload(&endpoint, test_png()),
            Err("Cannot reach the server".into())
        );
    }

    #[test]
    fn a_picture_over_the_limit_is_not_sent() {
        assert_eq!(
            upload("http://127.0.0.1:1/upload", vec![0; MAX_PNG + 1]),
            Err("The picture is too large".into())
        );
    }

    #[test]
    fn the_real_endpoint_is_https() {
        assert!(UPLOAD_URL.is_none_or(|url| url.starts_with("https://")));
    }
}
