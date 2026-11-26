use rustc_hash::FxHashMap;

pub const MAX_LISTED_PLAYERS: usize = 1 << 14;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkullOwner {
    Name(String),
    Texture(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileProperty {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkinModel {
    Classic,
    Slim,
}

impl SkinModel {
    pub fn default_for(uuid: u128) -> Self {
        let bits = (uuid >> 64) as u64 ^ uuid as u64;
        let hash = (bits >> 32) as i32 ^ bits as i32;
        if hash & 1 == 1 {
            Self::Slim
        } else {
            Self::Classic
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinTextures {
    pub skin_url: Option<String>,
    pub model: SkinModel,
    pub cape_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInfo {
    pub uuid: u128,
    pub name: String,
    pub properties: Vec<ProfileProperty>,
    pub gamemode: i32,
    pub ping: i32,
    pub display_name: Option<String>,
    pub textures: Option<SkinTextures>,
}

impl PlayerInfo {
    pub fn skin_model(&self) -> SkinModel {
        SkinModel::default_for(self.uuid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerListUpdate {
    Add(Vec<PlayerInfo>),
    Gamemode(Vec<(u128, i32)>),
    Latency(Vec<(u128, i32)>),
    DisplayName(Vec<(u128, Option<String>)>),
    Remove(Vec<u128>),
}

impl PlayerListUpdate {
    pub fn len(&self) -> usize {
        match self {
            Self::Add(v) => v.len(),
            Self::Gamemode(v) | Self::Latency(v) => v.len(),
            Self::DisplayName(v) => v.len(),
            Self::Remove(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Debug, Default)]
pub struct PlayerList {
    by_uuid: FxHashMap<u128, PlayerInfo>,
    generation: u64,
}

impl PlayerList {
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn apply(&mut self, update: PlayerListUpdate) {
        self.generation += 1;
        match update {
            PlayerListUpdate::Add(players) => {
                for info in players {
                    if self.by_uuid.len() < MAX_LISTED_PLAYERS
                        || self.by_uuid.contains_key(&info.uuid)
                    {
                        self.by_uuid.insert(info.uuid, info);
                    }
                }
            }
            PlayerListUpdate::Gamemode(entries) => {
                for (uuid, gamemode) in entries {
                    if let Some(info) = self.by_uuid.get_mut(&uuid) {
                        info.gamemode = gamemode;
                    }
                }
            }
            PlayerListUpdate::Latency(entries) => {
                for (uuid, ping) in entries {
                    if let Some(info) = self.by_uuid.get_mut(&uuid) {
                        info.ping = ping;
                    }
                }
            }
            PlayerListUpdate::DisplayName(entries) => {
                for (uuid, display_name) in entries {
                    if let Some(info) = self.by_uuid.get_mut(&uuid) {
                        info.display_name = display_name;
                    }
                }
            }
            PlayerListUpdate::Remove(uuids) => {
                for uuid in uuids {
                    self.by_uuid.remove(&uuid);
                }
            }
        }
    }

    pub fn get(&self, uuid: u128) -> Option<&PlayerInfo> {
        self.by_uuid.get(&uuid)
    }

    pub fn iter(&self) -> impl Iterator<Item = &PlayerInfo> {
        self.by_uuid.values()
    }

    pub fn len(&self) -> usize {
        self.by_uuid.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_uuid.is_empty()
    }

    pub fn clear(&mut self) {
        self.generation += 1;
        self.by_uuid.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(uuid: u128, name: &str) -> PlayerInfo {
        PlayerInfo {
            uuid,
            name: name.into(),
            properties: Vec::new(),
            gamemode: 0,
            ping: 0,
            display_name: None,
            textures: None,
        }
    }

    #[test]
    fn default_model_follows_java_uuid_hash_parity() {
        assert_eq!(SkinModel::default_for(0), SkinModel::Classic);
        assert_eq!(SkinModel::default_for(1), SkinModel::Slim);
        assert_eq!(SkinModel::default_for(1 << 64), SkinModel::Slim);
        assert_eq!(SkinModel::default_for(1 << 32), SkinModel::Slim);
        assert_eq!(SkinModel::default_for((1 << 64) | 1), SkinModel::Classic);
        assert_eq!(SkinModel::default_for((1 << 32) | 1), SkinModel::Classic);
        assert_eq!(SkinModel::default_for(2), SkinModel::Classic);
        let notch = 0x069a_79f4_44e9_4726_a5be_fca9_0e38_aaf5_u128;
        assert_eq!(SkinModel::default_for(notch), SkinModel::Classic);
        let hilo_odd = 0x0000_0000_0000_0001_0000_0001_0000_0000_u128;
        assert_eq!(SkinModel::default_for(hilo_odd), SkinModel::Classic);
    }

    #[test]
    fn updates_apply_to_listed_players_only() {
        let mut list = PlayerList::default();
        list.apply(PlayerListUpdate::Add(vec![
            info(1, "Alice"),
            info(2, "Bob"),
        ]));
        list.apply(PlayerListUpdate::Gamemode(vec![(1, 3), (9, 1)]));
        list.apply(PlayerListUpdate::Latency(vec![(2, 150)]));
        list.apply(PlayerListUpdate::DisplayName(vec![(
            1,
            Some("{\"text\":\"A\"}".into()),
        )]));
        assert_eq!(list.len(), 2);
        let alice = list.get(1).unwrap();
        assert_eq!(alice.gamemode, 3);
        assert_eq!(alice.display_name.as_deref(), Some("{\"text\":\"A\"}"));
        assert_eq!(list.get(2).unwrap().ping, 150);
        assert!(list.get(9).is_none());
        list.apply(PlayerListUpdate::DisplayName(vec![(1, None)]));
        assert_eq!(list.get(1).unwrap().display_name, None);
        list.apply(PlayerListUpdate::Remove(vec![1, 9]));
        assert_eq!(
            list.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["Bob"]
        );
        list.apply(PlayerListUpdate::Add(vec![info(2, "Bobby")]));
        assert_eq!(list.get(2).unwrap().name, "Bobby");
        list.clear();
        assert!(list.is_empty());
    }

    #[test]
    fn list_is_bounded() {
        let mut list = PlayerList::default();
        let many = (0..MAX_LISTED_PLAYERS as u128 + 5)
            .map(|i| info(i, "p"))
            .collect();
        list.apply(PlayerListUpdate::Add(many));
        assert_eq!(list.len(), MAX_LISTED_PLAYERS);
        list.apply(PlayerListUpdate::Add(vec![info(0, "first")]));
        assert_eq!(list.get(0).unwrap().name, "first");
    }
}
