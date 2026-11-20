use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProtocolVersion {
    V1_8_9,
    V1_21_11,
}

impl ProtocolVersion {
    pub const ALL: [ProtocolVersion; 2] = [ProtocolVersion::V1_8_9, ProtocolVersion::V1_21_11];

    pub const fn number(self) -> i32 {
        match self {
            ProtocolVersion::V1_8_9 => 47,
            ProtocolVersion::V1_21_11 => 774,
        }
    }

    pub const fn game_version(self) -> &'static str {
        match self {
            ProtocolVersion::V1_8_9 => "1.8.9",
            ProtocolVersion::V1_21_11 => "1.21.11",
        }
    }

    pub fn from_game_version(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.game_version() == id)
    }

    pub fn from_number(number: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.number() == number)
    }

    pub const fn has_configuration_state(self) -> bool {
        match self {
            ProtocolVersion::V1_8_9 => false,
            ProtocolVersion::V1_21_11 => true,
        }
    }
}

impl fmt::Display for ProtocolVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.game_version())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_names_round_trip() {
        for version in ProtocolVersion::ALL {
            assert_eq!(
                ProtocolVersion::from_number(version.number()),
                Some(version)
            );
            assert_eq!(
                ProtocolVersion::from_game_version(version.game_version()),
                Some(version)
            );
        }
        assert_eq!(ProtocolVersion::V1_8_9.number(), 47);
        assert_eq!(ProtocolVersion::V1_21_11.number(), 774);
        assert_eq!(ProtocolVersion::from_number(773), None);
        assert_eq!(ProtocolVersion::from_game_version("--help"), None);
    }

    #[test]
    fn only_new_versions_have_a_configuration_state() {
        assert!(!ProtocolVersion::V1_8_9.has_configuration_state());
        assert!(ProtocolVersion::V1_21_11.has_configuration_state());
        assert_eq!(ProtocolVersion::V1_21_11.to_string(), "1.21.11");
    }
}
