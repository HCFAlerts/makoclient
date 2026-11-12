use crate::{Auth, AuthError};

const TEXTURES: &str = "Minecraft textures";
const TEXTURE_HOSTS: [&str; 2] = [
    "http://textures.minecraft.net/texture/",
    "https://textures.minecraft.net/texture/",
];

pub(crate) fn texture_hash(url: &str) -> Option<&str> {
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
}
