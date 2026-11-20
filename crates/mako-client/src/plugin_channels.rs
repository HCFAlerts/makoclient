use std::collections::BTreeSet;

pub const REGISTER: &str = "REGISTER";
pub const UNREGISTER: &str = "UNREGISTER";
const MAX_CHANNELS: usize = 128;
const MAX_NAME_CHARS: usize = 20;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PluginChannels {
    registered: BTreeSet<String>,
}

impl PluginChannels {
    pub fn handle(&mut self, channel: &str, data: &[u8]) {
        match channel {
            REGISTER => {
                for name in names(data) {
                    if self.registered.len() >= MAX_CHANNELS {
                        break;
                    }
                    self.registered.insert(name.to_string());
                }
            }
            UNREGISTER => {
                for name in names(data) {
                    self.registered.remove(name);
                }
            }
            _ => {}
        }
    }

    pub fn contains(&self, channel: &str) -> bool {
        self.registered.contains(channel)
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.registered.len()
    }
}

fn names(data: &[u8]) -> impl Iterator<Item = &str> {
    data.split(|&byte| byte == 0)
        .filter_map(|part| std::str::from_utf8(part).ok())
        .filter(|name| !name.is_empty() && name.chars().count() <= MAX_NAME_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_and_unregister_track_names() {
        let mut channels = PluginChannels::default();
        channels.handle(REGISTER, b"BungeeCord\0WECUI\0");
        assert!(channels.contains("BungeeCord"));
        assert!(channels.contains("WECUI"));
        channels.handle(UNREGISTER, b"WECUI");
        assert!(!channels.contains("WECUI"));
        assert_eq!(channels.len(), 1);
    }

    #[test]
    fn bad_names_and_unknown_channels_are_ignored() {
        let mut channels = PluginChannels::default();
        channels.handle(REGISTER, b"\xff\xfe\0\0a-name-that-is-way-too-long\0ok");
        assert_eq!(channels.len(), 1);
        assert!(channels.contains("ok"));
        channels.handle("MC|Brand", b"vanilla");
        assert_eq!(channels.len(), 1);
    }

    #[test]
    fn the_set_is_capped() {
        let mut channels = PluginChannels::default();
        let data: Vec<u8> = (0..300)
            .flat_map(|i| format!("c{i}\0").into_bytes())
            .collect();
        channels.handle(REGISTER, &data);
        assert_eq!(channels.len(), MAX_CHANNELS);
    }
}
