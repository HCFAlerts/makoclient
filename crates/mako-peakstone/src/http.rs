//! The HTTP side for the launcher and the game (feature `http`): one blocking client with a timeout and size limits.

use std::io::Read;
use std::time::Duration;

use reqwest::blocking::Client;

use crate::catalog::{BASE_URL, MAX_SNAPSHOT_BYTES};
use crate::mods::Net;
use crate::sync::{Fetch, Reply};

/// The staging catalog, used by Dev builds until peakstone.app serves the API.
pub const STAGING_URL: &str = "https://pub-a8e779f70e9648dd8c48043975092c26.r2.dev";
const TIMEOUT: Duration = Duration::from_secs(10);

/// `MAKO_PEAKSTONE_URL` when it is an https address, else staging for Dev builds and peakstone.app otherwise.
pub fn base_url(dev: bool) -> String {
    std::env::var("MAKO_PEAKSTONE_URL")
        .ok()
        .filter(|url| url.starts_with("https://"))
        .unwrap_or_else(|| if dev { STAGING_URL } else { BASE_URL }.to_owned())
}

pub struct Http(Client);

impl Http {
    pub fn new(user_agent: &str) -> Result<Self, String> {
        Client::builder()
            .timeout(TIMEOUT)
            .user_agent(user_agent)
            .build()
            .map(Http)
            .map_err(|e| e.to_string())
    }
}

fn read_limited(response: reqwest::blocking::Response, limit: u64) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    response
        .take(limit + 1)
        .read_to_end(&mut body)
        .map_err(|e| e.to_string())?;
    if body.len() as u64 > limit {
        return Err(format!("the download is larger than {limit} bytes"));
    }
    Ok(body)
}

impl Fetch for Http {
    fn get(&self, url: &str, if_none_match: Option<&str>) -> Result<Reply, String> {
        let mut request = self.0.get(url);
        if let Some(etag) = if_none_match {
            request = request.header("If-None-Match", etag);
        }
        let response = request.send().map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let etag = response
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let body = read_limited(response, MAX_SNAPSHOT_BYTES as u64)?;
        Ok(Reply { status, etag, body })
    }
}

impl Net for Http {
    fn download(&self, url: &str, limit: u64) -> Result<Vec<u8>, String> {
        if !url.starts_with("https://") {
            return Err("the catalog gave a link that is not https".to_owned());
        }
        let response = self
            .0
            .get(url)
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|e| e.to_string())?;
        read_limited(response, limit)
    }
}
