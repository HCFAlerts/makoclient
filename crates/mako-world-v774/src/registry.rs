use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use rustc_hash::FxHashMap;
use serde::Deserialize;

use crate::{AIR, BlockState};

pub const MAX_REPORT_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_BLOCKS: usize = 8192;
pub const MAX_STATE_ID: u32 = 65_536;

#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("blocks report too large: {0} bytes")]
    FileTooLarge(u64),
    #[error("blocks report json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("too many blocks: {0}")]
    TooManyBlocks(usize),
    #[error("block state id {0} out of range")]
    StateOutOfRange(u32),
    #[error("duplicate block state id {0}")]
    DuplicateState(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockRenderClass {
    Air,
    Opaque,
    Cutout,
    Translucent,
    Liquid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockEntry {
    pub name: String,
    pub short_name: String,
    pub default_state: BlockState,
    pub render_class: BlockRenderClass,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockStateInfo {
    pub block: u16,
    pub properties: Box<[(Box<str>, Box<str>)]>,
    pub variant_key: Box<str>,
}

#[derive(Debug, Clone, Default)]
pub struct BlockRegistry {
    blocks: Vec<BlockEntry>,
    states: Vec<Option<BlockStateInfo>>,
    by_name: FxHashMap<String, u16>,
}

#[derive(Deserialize)]
struct RawBlock {
    #[serde(default)]
    states: Vec<RawState>,
}

#[derive(Deserialize)]
struct RawState {
    id: u32,
    #[serde(default)]
    default: bool,
    #[serde(default)]
    properties: BTreeMap<String, String>,
}

impl BlockRegistry {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_file(path: &Path) -> Result<Self, RegistryError> {
        let file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        if len > MAX_REPORT_BYTES as u64 {
            return Err(RegistryError::FileTooLarge(len));
        }
        let mut bytes = Vec::with_capacity(len as usize);
        file.take(MAX_REPORT_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > MAX_REPORT_BYTES {
            return Err(RegistryError::FileTooLarge(bytes.len() as u64));
        }
        Self::from_blocks_report(&bytes)
    }

    pub fn from_blocks_report(bytes: &[u8]) -> Result<Self, RegistryError> {
        if bytes.len() > MAX_REPORT_BYTES {
            return Err(RegistryError::FileTooLarge(bytes.len() as u64));
        }
        let raw: BTreeMap<String, RawBlock> = serde_json::from_slice(bytes)?;
        if raw.len() > MAX_BLOCKS {
            return Err(RegistryError::TooManyBlocks(raw.len()));
        }

        let mut max_id = 0u32;
        let mut any_state = false;
        for block in raw.values() {
            for state in &block.states {
                if state.id >= MAX_STATE_ID {
                    return Err(RegistryError::StateOutOfRange(state.id));
                }
                max_id = max_id.max(state.id);
                any_state = true;
            }
        }

        let mut blocks = Vec::with_capacity(raw.len());
        let mut by_name = FxHashMap::default();
        let mut states = if any_state {
            vec![None; max_id as usize + 1]
        } else {
            Vec::new()
        };

        for (name, raw_block) in raw {
            let Some(default_raw) = raw_block
                .states
                .iter()
                .find(|s| s.default)
                .or_else(|| raw_block.states.first())
            else {
                continue;
            };
            let block_index = blocks.len() as u16;
            let short_name = name.strip_prefix("minecraft:").unwrap_or(&name).to_string();
            let render_class = classify_render_class(&short_name);
            by_name.insert(name.clone(), block_index);
            blocks.push(BlockEntry {
                name,
                short_name,
                default_state: default_raw.id,
                render_class,
            });

            for state in raw_block.states {
                let slot = &mut states[state.id as usize];
                if slot.is_some() {
                    return Err(RegistryError::DuplicateState(state.id));
                }
                let variant_key = format_variant_key(&state.properties).into_boxed_str();
                let properties: Box<[(Box<str>, Box<str>)]> = state
                    .properties
                    .into_iter()
                    .map(|(k, v)| (k.into_boxed_str(), v.into_boxed_str()))
                    .collect();
                *slot = Some(BlockStateInfo {
                    block: block_index,
                    properties,
                    variant_key,
                });
            }
        }

        Ok(Self {
            blocks,
            states,
            by_name,
        })
    }

    pub fn state(&self, id: BlockState) -> Option<&BlockStateInfo> {
        self.states.get(id as usize)?.as_ref()
    }

    pub fn block(&self, id: BlockState) -> Option<&BlockEntry> {
        let info = self.state(id)?;
        self.blocks.get(usize::from(info.block))
    }

    pub fn block_name(&self, id: BlockState) -> Option<&str> {
        self.block(id).map(|b| b.name.as_str())
    }

    pub fn short_name(&self, id: BlockState) -> Option<&str> {
        self.block(id).map(|b| b.short_name.as_str())
    }

    pub fn render_class(&self, id: BlockState) -> BlockRenderClass {
        match self.block(id) {
            Some(entry) => entry.render_class,
            None if id == AIR => BlockRenderClass::Air,
            None => BlockRenderClass::Opaque,
        }
    }

    pub fn is_air(&self, id: BlockState) -> bool {
        self.render_class(id) == BlockRenderClass::Air
    }

    pub fn default_state(&self, name: &str) -> Option<BlockState> {
        let idx = if name.contains(':') {
            self.by_name.get(name).copied()
        } else {
            self.by_name
                .get(name)
                .copied()
                .or_else(|| self.by_name.get(&format!("minecraft:{name}")).copied())
        }?;
        Some(self.blocks[usize::from(idx)].default_state)
    }

    pub fn state_count(&self) -> usize {
        self.states.len()
    }

    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }
}

fn format_variant_key(properties: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    for (i, (k, v)) in properties.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(k);
        out.push('=');
        out.push_str(v);
    }
    out
}

fn classify_render_class(short_name: &str) -> BlockRenderClass {
    if matches!(short_name, "air" | "cave_air" | "void_air") {
        return BlockRenderClass::Air;
    }
    if matches!(short_name, "water" | "lava" | "bubble_column") {
        return BlockRenderClass::Liquid;
    }
    if matches!(
        short_name,
        "ice" | "frosted_ice" | "slime_block" | "honey_block" | "nether_portal" | "tinted_glass"
    ) || short_name.ends_with("_stained_glass")
        || short_name.ends_with("_stained_glass_pane")
    {
        return BlockRenderClass::Translucent;
    }
    if short_name.starts_with("potted_")
        || [
            "_leaves",
            "_sapling",
            "_door",
            "_trapdoor",
            "_bars",
            "_rail",
            "_torch",
            "_lantern",
            "_flower",
            "_tulip",
            "_mushroom",
            "_coral",
            "_coral_fan",
            "_vine",
            "_vines",
            "_vines_plant",
            "_bush",
            "_fern",
            "_grass",
            "_roots",
            "_sprouts",
            "_blossom",
            "_carpet",
            "_copper_grate",
            "_amethyst_bud",
        ]
        .iter()
        .any(|suffix| short_name.ends_with(suffix))
        || matches!(
            short_name,
            "glass"
                | "glass_pane"
                | "iron_bars"
                | "vine"
                | "ladder"
                | "cobweb"
                | "sugar_cane"
                | "cactus"
                | "rail"
                | "torch"
                | "soul_torch"
                | "redstone_torch"
                | "redstone_wire"
                | "tripwire"
                | "fire"
                | "soul_fire"
                | "lily_pad"
                | "wheat"
                | "carrots"
                | "potatoes"
                | "beetroots"
                | "nether_wart"
                | "sweet_berry_bush"
                | "glow_lichen"
                | "sculk_vein"
                | "tall_grass"
                | "short_grass"
                | "fern"
                | "large_fern"
                | "dead_bush"
                | "dandelion"
                | "poppy"
                | "blue_orchid"
                | "allium"
                | "azure_bluet"
                | "oxeye_daisy"
                | "cornflower"
                | "lily_of_the_valley"
                | "wither_rose"
                | "sunflower"
                | "lilac"
                | "rose_bush"
                | "peony"
                | "spawner"
                | "trial_spawner"
                | "vault"
                | "chain"
                | "iron_chain"
                | "barrier"
                | "light"
                | "scaffolding"
                | "bamboo"
                | "bamboo_sapling"
                | "seagrass"
                | "tall_seagrass"
                | "kelp"
                | "kelp_plant"
                | "beacon"
                | "end_rod"
                | "amethyst_cluster"
                | "pointed_dripstone"
                | "big_dripleaf"
                | "small_dripleaf"
                | "mangrove_propagule"
                | "chorus_plant"
                | "chorus_flower"
                | "copper_grate"
        )
    {
        return BlockRenderClass::Cutout;
    }
    BlockRenderClass::Opaque
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_REPORT: &[u8] = br#"{
        "minecraft:air": {
            "states": [{"id": 0, "default": true}]
        },
        "minecraft:stone": {
            "states": [{"id": 1, "default": true}]
        },
        "minecraft:oak_stairs": {
            "states": [
                {"id": 10, "properties": {"waterlogged": "false", "facing": "north", "half": "bottom"}},
                {"id": 11, "default": true, "properties": {"half": "top", "facing": "east", "waterlogged": "true"}}
            ]
        },
        "minecraft:oak_leaves": {
            "states": [{"id": 20, "default": true}]
        },
        "minecraft:blue_stained_glass": {
            "states": [{"id": 21, "default": true}]
        },
        "minecraft:water": {
            "states": [{"id": 22, "default": true, "properties": {"level": "0"}}]
        }
    }"#;

    #[test]
    fn parses_blocks_report_and_sorts_variant_keys() {
        let reg = BlockRegistry::from_blocks_report(SAMPLE_REPORT).unwrap();
        assert_eq!(reg.block_count(), 6);
        assert_eq!(reg.state_count(), 23);

        assert!(reg.is_air(0));
        assert!(!reg.is_air(1));
        assert_eq!(reg.block_name(1), Some("minecraft:stone"));
        assert_eq!(reg.short_name(1), Some("stone"));
        assert_eq!(reg.default_state("minecraft:oak_stairs"), Some(11));
        assert_eq!(reg.default_state("oak_stairs"), Some(11));
        assert_eq!(reg.default_state("minecraft:missing"), None);

        let stair = reg.state(10).unwrap();
        assert_eq!(
            stair.variant_key.as_ref(),
            "facing=north,half=bottom,waterlogged=false"
        );
        let stair_def = reg.state(11).unwrap();
        assert_eq!(
            stair_def.variant_key.as_ref(),
            "facing=east,half=top,waterlogged=true"
        );
        assert_eq!(reg.state(1).unwrap().variant_key.as_ref(), "");

        assert_eq!(reg.render_class(0), BlockRenderClass::Air);
        assert_eq!(reg.render_class(1), BlockRenderClass::Opaque);
        assert_eq!(reg.render_class(20), BlockRenderClass::Cutout);
        assert_eq!(reg.render_class(21), BlockRenderClass::Translucent);
        assert_eq!(reg.render_class(22), BlockRenderClass::Liquid);
    }

    #[test]
    fn rejects_duplicate_out_of_range_and_bad_json() {
        let dup = br#"{
            "minecraft:a": {"states": [{"id": 5}]},
            "minecraft:b": {"states": [{"id": 5}]}
        }"#;
        assert!(matches!(
            BlockRegistry::from_blocks_report(dup),
            Err(RegistryError::DuplicateState(5))
        ));

        let big = format!(r#"{{"minecraft:a": {{"states": [{{"id": {MAX_STATE_ID}}}]}}}}"#);
        assert!(matches!(
            BlockRegistry::from_blocks_report(big.as_bytes()),
            Err(RegistryError::StateOutOfRange(MAX_STATE_ID))
        ));

        assert!(matches!(
            BlockRegistry::from_blocks_report(b"not json"),
            Err(RegistryError::Json(_))
        ));
    }
}
