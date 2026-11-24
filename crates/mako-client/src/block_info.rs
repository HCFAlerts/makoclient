use std::sync::Arc;

use mako_physics::ToolHint;
use mako_world::ItemStack;

use crate::chat::Translations;
use crate::hud_mods::{LookedAt, ToolLine};

#[derive(Default)]
pub struct BlockInfo {
    shown: Option<Shown>,
}

struct Shown {
    block: u16,
    stack: ItemStack,
    name: String,
    tool: Option<Tool>,
    lang: Arc<Translations>,
}

struct Tool {
    name: String,
    required: bool,
}

const ORES: [u16; 6] = [16, 21, 56, 73, 129, 153];
const LIT_REDSTONE_ORE: u16 = 74;
const REDSTONE_ORE: u16 = 73;

pub fn describe(block: u16, meta: u8) -> Option<(ItemStack, Option<ToolHint>)> {
    let (item, damage) = match block {
        LIT_REDSTONE_ORE => (REDSTONE_ORE, 0),
        ore if ORES.contains(&ore) => (ore, 0),
        _ => mako_inventory::items::pick_block_item(block, meta)?,
    };
    Some((
        ItemStack::new(item, 1, damage),
        mako_physics::tool_hint(block),
    ))
}

impl BlockInfo {
    pub fn update(&mut self, target: Option<(u16, u8)>, lang: &Arc<Translations>) {
        let Some((block, meta)) = target else {
            self.shown = None;
            return;
        };
        let Some((stack, hint)) = describe(block, meta) else {
            self.shown = None;
            return;
        };
        if let Some(shown) = &self.shown
            && shown.block == block
            && shown.stack.item == stack.item
            && shown.stack.damage == stack.damage
            && Arc::ptr_eq(&shown.lang, lang)
        {
            return;
        }
        let tool = hint.map(|hint| Tool {
            name: crate::tooltip::display_name(&ItemStack::new(hint.item, 1, 0), lang),
            required: hint.required,
        });
        self.shown = Some(Shown {
            block,
            name: crate::tooltip::display_name(&stack, lang),
            stack,
            tool,
            lang: Arc::clone(lang),
        });
    }

    pub fn view(&self, held: Option<u16>) -> Option<LookedAt<'_>> {
        let shown = self.shown.as_ref()?;
        Some(LookedAt {
            stack: &shown.stack,
            name: &shown.name,
            tool: shown.tool.as_ref().map(|tool| ToolLine {
                name: &tool.name,
                required: tool.required,
                held_works: mako_physics::can_harvest_with(held, shown.block),
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lang() -> Arc<Translations> {
        Arc::new(Translations::parse(
            "tile.stone.stone.name=Stone\ntile.oreDiamond.name=Diamond Ore\ntile.log.oak.name=Oak Wood\nitem.pickaxeWood.name=Wooden Pickaxe\nitem.pickaxeIron.name=Iron Pickaxe\nitem.hatchetWood.name=Wooden Axe\n",
        ))
    }

    #[test]
    fn lookup_uses_the_pick_block_item_and_public_tool_rules() {
        let (stack, hint) = describe(1, 0).unwrap();
        assert_eq!((stack.item, stack.damage), (1, 0));
        assert_eq!(
            hint,
            Some(ToolHint {
                item: 270,
                required: true
            })
        );
        let (stack, hint) = describe(17, 2).unwrap();
        assert_eq!((stack.item, stack.damage), (17, 2));
        assert_eq!(
            hint,
            Some(ToolHint {
                item: 271,
                required: false
            })
        );
        let (stack, _) = describe(56, 0).unwrap();
        assert_eq!(stack.item, 56);
        let (stack, _) = describe(74, 0).unwrap();
        assert_eq!(stack.item, 73);
        assert!(describe(0, 0).is_none());
    }

    #[test]
    fn shows_runtime_names_and_whether_the_held_item_can_mine_it() {
        let lang = lang();
        let mut info = BlockInfo::default();
        assert!(info.view(None).is_none());
        info.update(Some((56, 0)), &lang);
        let view = info.view(None).unwrap();
        assert_eq!(view.name, "Diamond Ore");
        let tool = view.tool.unwrap();
        assert_eq!(tool.name, "Iron Pickaxe");
        assert!(tool.required && !tool.held_works);
        assert!(info.view(Some(278)).unwrap().tool.unwrap().held_works);
        assert!(!info.view(Some(274)).unwrap().tool.unwrap().held_works);
        info.update(Some((17, 0)), &lang);
        let tool = info.view(None).unwrap().tool.unwrap();
        assert_eq!(tool.name, "Wooden Axe");
        assert!(!tool.required);
        info.update(None, &lang);
        assert!(info.view(None).is_none());
    }

    #[test]
    fn keeps_the_cached_name_while_the_target_does_not_change() {
        let lang = lang();
        let mut info = BlockInfo::default();
        info.update(Some((1, 0)), &lang);
        let first = info.view(None).unwrap().name.as_ptr();
        info.update(Some((1, 0)), &lang);
        assert_eq!(info.view(None).unwrap().name.as_ptr(), first);
        let other = Arc::new(Translations::parse("tile.stone.stone.name=Kámen\n"));
        info.update(Some((1, 0)), &other);
        assert_eq!(info.view(None).unwrap().name, "Kámen");
    }
}
