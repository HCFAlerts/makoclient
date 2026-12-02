use serde::Deserialize;
use serde_json::json;

use crate::{Auth, AuthError, GameSession, Secret, valid_name, valid_uuid};

const BACKEND: &str = "the Mako account server";
const MAX_TOKEN_LEN: usize = 512;
const MAX_ITEMS: usize = 256;
const MAX_ITEM_LEN: usize = 64;
pub const MAX_LOOKUP: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct BackendConfig {
    pub beta_gate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Me {
    pub uuid: String,
    pub name: String,
    pub entitlements: Vec<String>,
    pub cosmetics: Vec<String>,
    #[serde(default)]
    pub equipped: Equipped,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Equipped {
    #[serde(default)]
    pub cape: Option<String>,
}

impl Equipped {
    fn valid(&self) -> bool {
        self.cape.as_deref().is_none_or(valid_item)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PlayerCosmetics {
    pub uuid: String,
    #[serde(default)]
    pub cape: Option<String>,
}

/// Something the in-game Store can sell: the item, the price as display text and the Stripe payment link address.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct StoreOffer {
    pub item: String,
    pub price: String,
    pub url: String,
}

const MAX_OFFERS: usize = 32;
const MAX_PRICE_LEN: usize = 16;
const CHECKOUT: &str = "https://buy.stripe.com/";

impl StoreOffer {
    fn valid(&self) -> bool {
        valid_item(&self.item)
            && (1..=MAX_PRICE_LEN).contains(&self.price.chars().count())
            && !self.price.chars().any(char::is_control)
            && self.url.len() <= 256
            && self.url.strip_prefix(CHECKOUT).is_some_and(|rest| {
                !rest.is_empty()
                    && rest
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
            })
    }
}

#[derive(Deserialize)]
struct StoreReply {
    offers: Vec<StoreOffer>,
}

#[derive(Deserialize)]
struct EquipReply {
    equipped: Equipped,
}

#[derive(Deserialize)]
struct LookupReply {
    players: Vec<PlayerCosmetics>,
}

impl Me {
    pub fn has(&self, entitlement: &str) -> bool {
        self.entitlements.iter().any(|item| item == entitlement)
    }
}

#[derive(Deserialize)]
struct Start {
    server_id: String,
}

#[derive(Deserialize)]
struct Finish {
    token: String,
}

fn valid_server_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_hexdigit())
}

fn valid_item(item: &str) -> bool {
    (1..=MAX_ITEM_LEN).contains(&item.len())
        && item
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

fn status_error(status: u16) -> AuthError {
    match status {
        429 => AuthError::RateLimited,
        status => AuthError::Status {
            service: BACKEND,
            status,
        },
    }
}

pub const MAX_CODE_CHARS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Redeem {
    Granted(Vec<String>),
    Invalid,
    Used,
    Owned,
}

#[derive(Deserialize)]
struct RedeemReply {
    granted: Vec<String>,
}

#[derive(Deserialize)]
struct ErrorReply {
    error: String,
}

fn valid_code(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= MAX_CODE_CHARS
        && code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b' ')
}

impl Auth {
    pub fn backend_config(&self) -> Result<BackendConfig, AuthError> {
        let url = format!("{}/v1/config", self.endpoints().backend);
        let reply = self.send(self.http().get(url))?;
        if !reply.status.is_success() {
            return Err(status_error(reply.status.as_u16()));
        }
        reply.json(BACKEND)
    }

    pub fn backend_login(&self, session: &GameSession) -> Result<Secret, AuthError> {
        let base = &self.endpoints().backend;
        let reply = self.send(self.http().post(format!("{base}/v1/login/start")))?;
        if !reply.status.is_success() {
            return Err(status_error(reply.status.as_u16()));
        }
        let start: Start = reply.json(BACKEND)?;
        if !valid_server_id(&start.server_id) {
            return Err(AuthError::Unexpected(BACKEND));
        }
        self.join_server(session, &start.server_id)?;
        let body = json!({"username": session.name, "server_id": start.server_id});
        let reply = self.send(
            self.http()
                .post(format!("{base}/v1/login/finish"))
                .json(&body),
        )?;
        if !reply.status.is_success() {
            return Err(status_error(reply.status.as_u16()));
        }
        let finish: Finish = reply.json(BACKEND)?;
        if finish.token.len() > MAX_TOKEN_LEN || !crate::valid_token(&finish.token) {
            return Err(AuthError::Unexpected(BACKEND));
        }
        Ok(Secret::new(finish.token))
    }

    pub fn backend_me(&self, token: &Secret) -> Result<Me, AuthError> {
        let url = format!("{}/v1/me", self.endpoints().backend);
        let reply = self.send(self.http().get(url).bearer_auth(token.expose()))?;
        match reply.status.as_u16() {
            200..=299 => {}
            401 => return Err(AuthError::InvalidSession),
            status => return Err(status_error(status)),
        }
        let me: Me = reply.json(BACKEND)?;
        let items_ok = |items: &[String]| {
            items.len() <= MAX_ITEMS && items.iter().all(|item| valid_item(item))
        };
        if !valid_uuid(&me.uuid)
            || !valid_name(&me.name)
            || !items_ok(&me.entitlements)
            || !items_ok(&me.cosmetics)
            || !me.equipped.valid()
        {
            return Err(AuthError::Unexpected(BACKEND));
        }
        Ok(me)
    }

    pub fn backend_equip(&self, token: &Secret, cape: Option<&str>) -> Result<Equipped, AuthError> {
        if cape.is_some_and(|item| !valid_item(item)) {
            return Err(AuthError::Unexpected(BACKEND));
        }
        let url = format!("{}/v1/me/equipped", self.endpoints().backend);
        let reply = self.send(
            self.http()
                .put(url)
                .bearer_auth(token.expose())
                .json(&json!({ "cape": cape })),
        )?;
        match reply.status.as_u16() {
            200..=299 => {}
            401 => return Err(AuthError::InvalidSession),
            status => return Err(status_error(status)),
        }
        let EquipReply { equipped } = reply.json(BACKEND)?;
        if !equipped.valid() {
            return Err(AuthError::Unexpected(BACKEND));
        }
        Ok(equipped)
    }

    pub fn backend_redeem(&self, token: &Secret, code: &str) -> Result<Redeem, AuthError> {
        if !valid_code(code) {
            return Ok(Redeem::Invalid);
        }
        let url = format!("{}/v1/me/redeem", self.endpoints().backend);
        let reply = self.send(
            self.http()
                .post(url)
                .bearer_auth(token.expose())
                .json(&json!({ "code": code })),
        )?;
        match reply.status.as_u16() {
            200..=299 => {
                let RedeemReply { granted } = reply.json(BACKEND)?;
                if granted.is_empty()
                    || granted.len() > MAX_ITEMS
                    || !granted.iter().all(|item| valid_item(item))
                {
                    return Err(AuthError::Unexpected(BACKEND));
                }
                Ok(Redeem::Granted(granted))
            }
            401 => Err(AuthError::InvalidSession),
            429 => Err(AuthError::RateLimited),
            status @ (400 | 409) => match reply.json::<ErrorReply>(BACKEND)?.error.as_str() {
                "code_invalid" => Ok(Redeem::Invalid),
                "code_used" => Ok(Redeem::Used),
                "already_owned" => Ok(Redeem::Owned),
                _ => Err(status_error(status)),
            },
            status => Err(status_error(status)),
        }
    }

    /// The Store's offers (`GET /v1/store`). Offers that are not a plain Stripe payment link are dropped.
    pub fn backend_store(&self) -> Result<Vec<StoreOffer>, AuthError> {
        let url = format!("{}/v1/store", self.endpoints().backend);
        let reply = self.send(self.http().get(url))?;
        if !reply.status.is_success() {
            return Err(status_error(reply.status.as_u16()));
        }
        let StoreReply { mut offers } = reply.json(BACKEND)?;
        offers.truncate(MAX_OFFERS);
        offers.retain(StoreOffer::valid);
        Ok(offers)
    }

    pub fn backend_lookup(&self, uuids: &[String]) -> Result<Vec<PlayerCosmetics>, AuthError> {
        if uuids.len() > MAX_LOOKUP || !uuids.iter().all(|uuid| valid_uuid(uuid)) {
            return Err(AuthError::Unexpected(BACKEND));
        }
        let url = format!("{}/v1/cosmetics/lookup", self.endpoints().backend);
        let reply = self.send(self.http().post(url).json(&json!({ "uuids": uuids })))?;
        if !reply.status.is_success() {
            return Err(status_error(reply.status.as_u16()));
        }
        let LookupReply { mut players } = reply.json(BACKEND)?;
        if players.len() > uuids.len() {
            return Err(AuthError::Unexpected(BACKEND));
        }
        for player in &mut players {
            player.uuid.make_ascii_lowercase();
        }
        players.retain(|player| {
            uuids
                .iter()
                .any(|uuid| uuid.eq_ignore_ascii_case(&player.uuid))
                && player.cape.as_deref().is_none_or(valid_item)
        });
        Ok(players)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::microsoft::tests::auth;
    use crate::minecraft::tests::UUID;
    use crate::mock::{MockServer, json};

    const SERVER_ID: &str = "0123456789abcdef0123456789abcdef01234567";

    fn session() -> GameSession {
        GameSession {
            name: "Notch".into(),
            uuid: UUID.into(),
            access_token: Secret::new("MC-TOKEN".into()),
        }
    }

    #[test]
    fn config_reads_the_gate() {
        let server = MockServer::start(|_| json(200, serde_json::json!({"beta_gate": true})));
        assert_eq!(
            auth(&server).backend_config(),
            Ok(BackendConfig { beta_gate: true })
        );
        assert_eq!(server.paths(), ["GET /v1/config"]);
    }

    #[test]
    fn config_errors_are_clear() {
        let server = MockServer::start(|_| json(503, serde_json::json!({})));
        assert_eq!(
            auth(&server).backend_config(),
            Err(AuthError::Status {
                service: BACKEND,
                status: 503
            })
        );
        let server = MockServer::start(|_| json(200, serde_json::json!({"beta_gate": "yes"})));
        assert_eq!(
            auth(&server).backend_config(),
            Err(AuthError::Unexpected(BACKEND))
        );
    }

    #[test]
    fn login_joins_at_mojang_and_sends_only_the_name_and_server_id_to_us() {
        let server = MockServer::start(|request| match request.path.as_str() {
            "/v1/login/start" => json(200, serde_json::json!({"server_id": SERVER_ID})),
            "/session/minecraft/join" => {
                assert_eq!(request.json()["accessToken"], "MC-TOKEN");
                assert_eq!(request.json()["serverId"], SERVER_ID);
                (204, Vec::new())
            }
            "/v1/login/finish" => {
                assert!(!request.body.contains("MC-TOKEN"));
                assert!(request.header("authorization").is_none());
                assert_eq!(
                    request.json(),
                    serde_json::json!({"username": "Notch", "server_id": SERVER_ID})
                );
                json(200, serde_json::json!({"token": "m1.payload.mac"}))
            }
            other => panic!("unexpected {other}"),
        });
        let token = auth(&server).backend_login(&session()).unwrap();
        assert_eq!(token.expose(), "m1.payload.mac");
        assert_eq!(
            server.paths(),
            [
                "POST /v1/login/start",
                "POST /session/minecraft/join",
                "POST /v1/login/finish"
            ]
        );
    }

    #[test]
    fn login_stops_when_the_join_fails_or_the_answers_are_bad() {
        let server = MockServer::start(|request| match request.path.as_str() {
            "/v1/login/start" => json(200, serde_json::json!({"server_id": SERVER_ID})),
            _ => json(
                403,
                serde_json::json!({"error": "ForbiddenOperationException"}),
            ),
        });
        assert_eq!(
            auth(&server).backend_login(&session()).err(),
            Some(AuthError::InvalidSession)
        );
        assert_eq!(server.paths().len(), 2);

        let server = MockServer::start(|_| json(200, serde_json::json!({"server_id": "not hex!"})));
        assert_eq!(
            auth(&server).backend_login(&session()).err(),
            Some(AuthError::Unexpected(BACKEND))
        );
        assert_eq!(server.paths().len(), 1);

        let server = MockServer::start(|request| match request.path.as_str() {
            "/v1/login/start" => json(200, serde_json::json!({"server_id": SERVER_ID})),
            "/session/minecraft/join" => (204, Vec::new()),
            _ => json(401, serde_json::json!({"error": "not_joined"})),
        });
        assert_eq!(
            auth(&server).backend_login(&session()).err(),
            Some(AuthError::Status {
                service: BACKEND,
                status: 401
            })
        );
    }

    #[test]
    fn me_sends_the_bearer_token_and_validates_the_answer() {
        let server = MockServer::start(|request| {
            assert_eq!(request.header("authorization"), Some("Bearer m1.a.b"));
            json(
                200,
                serde_json::json!({
                    "uuid": UUID,
                    "name": "Notch",
                    "entitlements": ["beta"],
                    "cosmetics": ["mako_beta"]
                }),
            )
        });
        let me = auth(&server)
            .backend_me(&Secret::new("m1.a.b".into()))
            .unwrap();
        assert!(me.has("beta"));
        assert!(!me.has("admin"));
        assert_eq!(me.cosmetics, ["mako_beta"]);
    }

    #[test]
    fn me_rejects_bad_answers_and_expired_tokens() {
        let token = Secret::new("m1.a.b".into());
        let server = MockServer::start(|_| json(401, serde_json::json!({})));
        assert_eq!(
            auth(&server).backend_me(&token).err(),
            Some(AuthError::InvalidSession)
        );
        let server = MockServer::start(|_| {
            json(
                200,
                serde_json::json!({
                    "uuid": UUID,
                    "name": "Notch",
                    "entitlements": ["Bad Item"],
                    "cosmetics": []
                }),
            )
        });
        assert_eq!(
            auth(&server).backend_me(&token).err(),
            Some(AuthError::Unexpected(BACKEND))
        );
    }

    #[test]
    fn me_reads_the_equipped_cape() {
        let server = MockServer::start(|_| {
            json(
                200,
                serde_json::json!({
                    "uuid": UUID,
                    "name": "Notch",
                    "entitlements": [],
                    "cosmetics": ["mako_beta"],
                    "equipped": {"cape": "mako_beta"}
                }),
            )
        });
        let me = auth(&server)
            .backend_me(&Secret::new("m1.a.b".into()))
            .unwrap();
        assert_eq!(me.equipped.cape.as_deref(), Some("mako_beta"));
    }

    #[test]
    fn equip_sends_the_cape_with_the_token() {
        let server = MockServer::start(|request| {
            assert_eq!(request.header("authorization"), Some("Bearer m1.a.b"));
            assert_eq!(request.json(), serde_json::json!({"cape": "mako_beta"}));
            json(200, serde_json::json!({"equipped": {"cape": "mako_beta"}}))
        });
        let token = Secret::new("m1.a.b".into());
        let equipped = auth(&server)
            .backend_equip(&token, Some("mako_beta"))
            .unwrap();
        assert_eq!(equipped.cape.as_deref(), Some("mako_beta"));
        assert_eq!(server.paths(), ["PUT /v1/me/equipped"]);

        let server = MockServer::start(|request| {
            assert_eq!(request.json(), serde_json::json!({"cape": null}));
            json(200, serde_json::json!({"equipped": {"cape": null}}))
        });
        assert_eq!(
            auth(&server).backend_equip(&token, None),
            Ok(Equipped::default())
        );
    }

    #[test]
    fn redeem_sends_the_code_and_reads_every_answer() {
        let token = Secret::new("m1.a.b".into());
        let server = MockServer::start(|request| {
            assert_eq!(request.header("authorization"), Some("Bearer m1.a.b"));
            assert_eq!(request.json(), serde_json::json!({"code": "MAKO-1"}));
            json(200, serde_json::json!({"granted": ["beta", "mako_beta"]}))
        });
        assert_eq!(
            auth(&server).backend_redeem(&token, "MAKO-1"),
            Ok(Redeem::Granted(vec!["beta".into(), "mako_beta".into()]))
        );
        assert_eq!(server.paths(), ["POST /v1/me/redeem"]);

        for (status, error, expected) in [
            (400, "code_invalid", Ok(Redeem::Invalid)),
            (409, "code_used", Ok(Redeem::Used)),
            (409, "already_owned", Ok(Redeem::Owned)),
            (401, "unauthorized", Err(AuthError::InvalidSession)),
            (429, "rate_limited", Err(AuthError::RateLimited)),
        ] {
            let server =
                MockServer::start(move |_| json(status, serde_json::json!({ "error": error })));
            assert_eq!(auth(&server).backend_redeem(&token, "A"), expected);
        }

        let server = MockServer::start(|_| json(200, serde_json::json!({"granted": ["Bad"]})));
        assert_eq!(
            auth(&server).backend_redeem(&token, "A"),
            Err(AuthError::Unexpected(BACKEND))
        );
        let server = MockServer::start(|_| panic!("must not be called"));
        for bad in ["", "a\u{e9}", &"A".repeat(65)] {
            assert_eq!(
                auth(&server).backend_redeem(&token, bad),
                Ok(Redeem::Invalid)
            );
        }
    }

    #[test]
    fn equip_errors_are_clear() {
        let token = Secret::new("m1.a.b".into());
        let server = MockServer::start(|_| json(403, serde_json::json!({"error": "not_owned"})));
        assert_eq!(
            auth(&server).backend_equip(&token, Some("mako_beta")),
            Err(AuthError::Status {
                service: BACKEND,
                status: 403
            })
        );
        let server = MockServer::start(|_| json(401, serde_json::json!({})));
        assert_eq!(
            auth(&server).backend_equip(&token, None),
            Err(AuthError::InvalidSession)
        );
        let server = MockServer::start(|_| panic!("must not be called"));
        assert_eq!(
            auth(&server).backend_equip(&token, Some("Bad Item")),
            Err(AuthError::Unexpected(BACKEND))
        );
    }

    #[test]
    fn lookup_keeps_only_requested_players_with_valid_items() {
        let other = "f".repeat(32);
        let server = MockServer::start(move |request| {
            assert!(request.header("authorization").is_none());
            assert_eq!(request.json()["uuids"].as_array().map(Vec::len), Some(2));
            json(
                200,
                serde_json::json!({"players": [
                    {"uuid": UUID.to_uppercase(), "cape": "mako_beta"},
                    {"uuid": "e".repeat(32), "cape": "mako_beta"}
                ]}),
            )
        });
        let players = auth(&server)
            .backend_lookup(&[UUID.to_string(), other])
            .unwrap();
        assert_eq!(
            players,
            [PlayerCosmetics {
                uuid: UUID.to_lowercase(),
                cape: Some("mako_beta".into())
            }]
        );
    }

    #[test]
    fn lookup_keeps_mako_players_without_a_cape() {
        let other = "f".repeat(32);
        let server = MockServer::start(|_| {
            json(
                200,
                serde_json::json!({"players": [{"uuid": "F".repeat(32)}]}),
            )
        });
        let players = auth(&server)
            .backend_lookup(&[UUID.to_string(), other.clone()])
            .unwrap();
        assert_eq!(
            players,
            [PlayerCosmetics {
                uuid: other,
                cape: None
            }]
        );
    }

    #[test]
    fn lookup_rejects_bad_requests_and_answers() {
        let server = MockServer::start(|_| panic!("must not be called"));
        let too_many = vec![UUID.to_string(); MAX_LOOKUP + 1];
        assert!(auth(&server).backend_lookup(&too_many).is_err());
        assert!(auth(&server).backend_lookup(&["nope".into()]).is_err());
        let server = MockServer::start(|_| {
            json(
                200,
                serde_json::json!({"players": [
                    {"uuid": UUID, "cape": "x"},
                    {"uuid": UUID, "cape": "y"}
                ]}),
            )
        });
        assert_eq!(
            auth(&server).backend_lookup(&[UUID.to_string()]),
            Err(AuthError::Unexpected(BACKEND))
        );
        let server = MockServer::start(|_| json(429, serde_json::json!({})));
        assert_eq!(
            auth(&server).backend_lookup(&[UUID.to_string()]),
            Err(AuthError::RateLimited)
        );
    }
    #[test]
    fn store_offers_keep_only_stripe_payment_links() {
        let server = MockServer::start(|_| {
            json(
                200,
                serde_json::json!({"offers": [
                    {"item": "mako_storm", "price": "€2.99", "url": "https://buy.stripe.com/abc_123"},
                    {"item": "mako_koi", "price": "€2.99", "url": "https://evil.example/pay"},
                    {"item": "Bad Item", "price": "€2.99", "url": "https://buy.stripe.com/x"},
                    {"item": "mako_abyss", "price": "", "url": "https://buy.stripe.com/y"}
                ]}),
            )
        });
        assert_eq!(
            auth(&server).backend_store(),
            Ok(vec![StoreOffer {
                item: "mako_storm".into(),
                price: "€2.99".into(),
                url: "https://buy.stripe.com/abc_123".into(),
            }])
        );
        assert_eq!(server.paths(), ["GET /v1/store"]);
    }
}
