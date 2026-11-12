use serde::Deserialize;

use crate::{Auth, AuthError, valid_uuid};

const TEXTURES: &str = "Minecraft textures";
const PROFILES: &str = "the Mojang profile server";
const TEXTURES_PROPERTY: &str = "textures";
const TEXTURE_HOSTS: [&str; 2] = [
    "http://textures.minecraft.net/texture/",
    "https://textures.minecraft.net/texture/",
];

#[derive(Deserialize)]
struct ProfileReply {
    #[serde(default)]
    properties: Vec<Property>,
}

#[derive(Deserialize)]
struct Property {
    name: String,
    value: String,
}

pub fn texture_hash(url: &str) -> Option<&str> {
    let hash = TEXTURE_HOSTS
        .iter()
        .find_map(|prefix| url.strip_prefix(prefix))?;
    ((1..=128).contains(&hash.len()) && hash.bytes().all(|c| c.is_ascii_hexdigit())).then_some(hash)
}

impl Auth {
    pub fn fetch_skin(&self, skin_url: &str) -> Result<Vec<u8>, AuthError> {
        let hash = texture_hash(skin_url).ok_or(AuthError::Unexpected(TEXTURES))?;
        let url = format!("{}{hash}", self.endpoints().textures);
        let reply = self.send(self.http().get(url))?;
        if !reply.status.is_success() {
            return Err(AuthError::Status {
                service: TEXTURES,
                status: reply.status.as_u16(),
            });
        }
        Ok(reply.body)
    }

    pub fn profile_textures(&self, uuid: &str) -> Result<Option<String>, AuthError> {
        if !valid_uuid(uuid) {
            return Err(AuthError::Unexpected(PROFILES));
        }
        let url = format!("{}{uuid}", self.endpoints().session_profile);
        let reply = self.send(self.http().get(url))?;
        if reply.status == reqwest::StatusCode::NO_CONTENT {
            return Ok(None);
        }
        if !reply.status.is_success() {
            return Err(AuthError::Status {
                service: PROFILES,
                status: reply.status.as_u16(),
            });
        }
        let profile: ProfileReply = reply.json(PROFILES)?;
        Ok(profile
            .properties
            .into_iter()
            .find(|p| p.name == TEXTURES_PROPERTY)
            .map(|p| p.value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::microsoft::tests::auth;
    use crate::mock::MockServer;

    #[test]
    fn only_minecraft_texture_urls_are_fetched_over_the_configured_host() {
        assert_eq!(
            texture_hash("http://textures.minecraft.net/texture/abc123"),
            Some("abc123")
        );
        for url in [
            "https://evil.example/texture/abc",
            "http://textures.minecraft.net/texture/../x",
            "http://textures.minecraft.net/texture/",
            "http://textures.minecraft.net.evil/texture/abc",
        ] {
            assert_eq!(texture_hash(url), None, "{url}");
        }
        let server = MockServer::start(|request| {
            assert_eq!(request.path, "/texture/abc123");
            (200, vec![1, 2, 3])
        });
        let auth = auth(&server);
        assert_eq!(
            auth.fetch_skin("http://textures.minecraft.net/texture/abc123")
                .unwrap(),
            [1, 2, 3]
        );
        assert!(auth.fetch_skin("https://evil.example/texture/abc").is_err());
        assert_eq!(server.paths().len(), 1);
    }

    #[test]
    fn profile_textures_come_from_the_public_profile_without_a_token() {
        let uuid = "069a79f444e94726a5befca90e38aaf5";
        let server = MockServer::start(|request| {
            assert_eq!(request.method, "GET");
            assert!(request.header("authorization").is_none());
            if request.path.ends_with("aaf5") {
                let body = r#"{"id":"x","name":"N","properties":[{"name":"other","value":"o"},{"name":"textures","value":"dGV4"}]}"#;
                (200, body.as_bytes().to_vec())
            } else {
                (204, Vec::new())
            }
        });
        let auth = auth(&server);
        assert_eq!(
            auth.profile_textures(uuid).unwrap().as_deref(),
            Some("dGV4")
        );
        let empty = "00000000000000000000000000000000";
        assert_eq!(auth.profile_textures(empty).unwrap(), None);
        assert!(auth.profile_textures("../etc").is_err());
        assert_eq!(
            server.paths(),
            [
                format!("GET /session/minecraft/profile/{uuid}"),
                format!("GET /session/minecraft/profile/{empty}"),
            ]
        );
    }
}
