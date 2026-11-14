use mako_world::ItemStack;

use crate::crafting_special as specials;
use crate::items::max_damage;
use crate::recipe_table::RECIPES;

pub const ANY_DAMAGE: i16 = 32767;

const SCAN: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Input {
    pub item: u16,
    pub damage: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Output {
    pub item: u16,
    pub count: u8,
    pub damage: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Special {
    ArmorDye,
    Firework,
    BannerCopy,
    BannerPattern,
    BookCloning,
    MapCloning,
    Repair,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipe {
    Shaped {
        width: u8,
        height: u8,
        inputs: &'static [Option<Input>],
        output: Output,
    },
    Shapeless {
        inputs: &'static [Input],
        output: Output,
    },
    Special(Special),
}

pub fn kept_cell(grid: &[Option<ItemStack>]) -> Option<usize> {
    specials::kept_cell(grid)
}

pub fn find(grid: &[Option<ItemStack>], columns: usize) -> Option<ItemStack> {
    RECIPES.iter().find_map(|recipe| match recipe {
        Recipe::Shaped {
            width,
            height,
            inputs,
            output,
        } => {
            if !shaped(grid, columns, *width, *height, inputs) {
                return None;
            }
            if output.count > 0 {
                Some(produced(output))
            } else {
                specials::map_extending(grid)
            }
        }
        Recipe::Shapeless { inputs, output } => {
            (output.count > 0 && shapeless(grid, inputs)).then(|| produced(output))
        }
        Recipe::Special(special) => match special {
            Special::Repair => repair(grid),
            Special::MapCloning => map_cloning(grid),
            Special::ArmorDye => specials::armor_dye(grid),
            Special::Firework => specials::firework(grid),
            Special::BannerCopy => specials::banner_copy(grid),
            Special::BannerPattern => specials::banner_pattern(grid, columns),
            Special::BookCloning => specials::book_cloning(grid),
        },
    })
}

fn produced(output: &Output) -> ItemStack {
    ItemStack::new(output.item, output.count, output.damage)
}

fn cell(
    grid: &[Option<ItemStack>],
    columns: usize,
    column: usize,
    row: usize,
) -> Option<&ItemStack> {
    if column < columns && row < columns {
        grid.get(column + row * columns)?.as_ref()
    } else {
        None
    }
}

fn input_matches(input: &Input, stack: &ItemStack) -> bool {
    input.item == stack.item && (input.damage == ANY_DAMAGE || input.damage == stack.damage)
}

struct Pattern<'a> {
    width: usize,
    height: usize,
    inputs: &'a [Option<Input>],
}

fn shaped(
    grid: &[Option<ItemStack>],
    columns: usize,
    width: u8,
    height: u8,
    inputs: &[Option<Input>],
) -> bool {
    let pattern = Pattern {
        width: usize::from(width),
        height: usize::from(height),
        inputs,
    };
    if pattern.width == 0
        || pattern.height == 0
        || pattern.width > SCAN
        || pattern.height > SCAN
        || inputs.len() != pattern.width * pattern.height
    {
        return false;
    }
    for top in 0..=SCAN - pattern.height {
        for left in 0..=SCAN - pattern.width {
            if shaped_at(grid, columns, &pattern, left, top, false)
                || shaped_at(grid, columns, &pattern, left, top, true)
            {
                return true;
            }
        }
    }
    false
}

fn shaped_at(
    grid: &[Option<ItemStack>],
    columns: usize,
    pattern: &Pattern<'_>,
    left: usize,
    top: usize,
    mirrored: bool,
) -> bool {
    for row in 0..SCAN {
        for column in 0..SCAN {
            let inside = column >= left
                && column < left + pattern.width
                && row >= top
                && row < top + pattern.height;
            let wanted = if inside {
                let offset = column - left;
                let offset = if mirrored {
                    pattern.width - 1 - offset
                } else {
                    offset
                };
                pattern.inputs[(row - top) * pattern.width + offset]
            } else {
                None
            };
            match (wanted, cell(grid, columns, column, row)) {
                (None, None) => {}
                (Some(input), Some(stack)) if input_matches(&input, stack) => {}
                _ => return false,
            }
        }
    }
    true
}

fn shapeless(grid: &[Option<ItemStack>], inputs: &[Input]) -> bool {
    if inputs.is_empty() || inputs.len() > grid.len() {
        return false;
    }
    let mut used = 0u16;
    let mut cells = 0;
    for stack in grid.iter().flatten() {
        cells += 1;
        let found = inputs
            .iter()
            .enumerate()
            .find(|(index, input)| used & (1 << index) == 0 && input_matches(input, stack));
        let Some((index, _)) = found else {
            return false;
        };
        used |= 1 << index;
    }
    cells == inputs.len()
}

fn repair(grid: &[Option<ItemStack>]) -> Option<ItemStack> {
    let mut cells = grid.iter().flatten();
    let first = cells.next()?;
    let second = cells.next()?;
    if cells.next().is_some() || first.item != second.item || first.count != 1 || second.count != 1
    {
        return None;
    }
    let max = i32::from(max_damage(first.item));
    if max == 0 {
        return None;
    }
    let remaining =
        (max - i32::from(first.damage)) + (max - i32::from(second.damage)) + max * 5 / 100;
    Some(ItemStack::new(
        first.item,
        1,
        (max - remaining).max(0) as i16,
    ))
}

fn map_cloning(grid: &[Option<ItemStack>]) -> Option<ItemStack> {
    let mut filled = None;
    let mut empty = 0u8;
    for stack in grid.iter().flatten() {
        match stack.item {
            358 => {
                if filled.is_some() {
                    return None;
                }
                filled = Some(stack);
            }
            395 => empty += 1,
            _ => return None,
        }
    }
    let filled = filled?;
    (empty > 0).then(|| ItemStack::new(358, empty + 1, filled.damage))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_world::Enchantment;

    fn stack(item: u16, count: u8) -> ItemStack {
        ItemStack::new(item, count, 0)
    }

    fn meta(item: u16, damage: i16) -> ItemStack {
        ItemStack::new(item, 1, damage)
    }

    fn grid(columns: usize, cells: &[(usize, ItemStack)]) -> Vec<Option<ItemStack>> {
        let mut out = vec![None; columns * columns];
        for (index, stack) in cells {
            out[*index] = Some(stack.clone());
        }
        out
    }

    fn table(cells: &[(usize, ItemStack)]) -> Vec<Option<ItemStack>> {
        grid(3, cells)
    }

    #[test]
    fn a_log_becomes_planks_in_any_player_cell() {
        for index in 0..4 {
            let found = find(&grid(2, &[(index, stack(17, 3))]), 2);
            assert_eq!(found, Some(stack(5, 4)), "cell {index}");
        }
    }

    #[test]
    fn log_metadata_picks_the_plank_type() {
        assert_eq!(
            find(&grid(2, &[(0, meta(17, 1))]), 2),
            Some(ItemStack::new(5, 4, 1))
        );
        assert_eq!(
            find(&grid(2, &[(0, meta(17, 3))]), 2),
            Some(ItemStack::new(5, 4, 3))
        );
        assert_eq!(
            find(&grid(3, &[(8, meta(162, 1))]), 3),
            Some(ItemStack::new(5, 4, 5))
        );
    }

    #[test]
    fn a_single_plank_is_a_button() {
        assert_eq!(find(&grid(2, &[(2, stack(5, 1))]), 2), Some(stack(143, 1)));
    }

    #[test]
    fn four_planks_make_a_crafting_table_at_any_offset() {
        for top in 0..2 {
            for left in 0..2 {
                let cells: Vec<(usize, ItemStack)> = (0..4)
                    .map(|i| (top * 3 + left + (i / 2) * 3 + i % 2, stack(5, 1)))
                    .collect();
                assert_eq!(find(&grid(3, &cells), 3), Some(stack(58, 1)));
            }
        }
        assert_eq!(
            find(
                &grid(
                    2,
                    &[
                        (0, stack(5, 1)),
                        (1, stack(5, 1)),
                        (2, stack(5, 1)),
                        (3, stack(5, 1))
                    ]
                ),
                2
            ),
            Some(stack(58, 1))
        );
    }

    #[test]
    fn any_damage_accepts_mixed_plank_types() {
        let cells = [
            (0, meta(5, 0)),
            (1, meta(5, 3)),
            (2, meta(5, 5)),
            (3, meta(5, 1)),
        ];
        assert_eq!(find(&grid(2, &cells), 2), Some(stack(58, 1)));
    }

    #[test]
    fn sticks_need_a_vertical_pair_and_planks_a_horizontal_one() {
        assert_eq!(
            find(&grid(2, &[(0, stack(5, 1)), (2, stack(5, 1))]), 2),
            Some(stack(280, 4))
        );
        assert_eq!(
            find(&grid(2, &[(1, stack(5, 1)), (3, stack(5, 1))]), 2),
            Some(stack(280, 4))
        );
        assert_eq!(
            find(&grid(2, &[(0, stack(5, 1)), (1, stack(5, 1))]), 2),
            Some(stack(72, 1))
        );
    }

    #[test]
    fn a_stone_pickaxe_matches_in_the_table() {
        let cells = [
            (0, stack(4, 1)),
            (1, stack(4, 1)),
            (2, stack(4, 1)),
            (4, stack(280, 1)),
            (7, stack(280, 1)),
        ];
        assert_eq!(find(&table(&cells), 3), Some(stack(274, 1)));
    }

    #[test]
    fn a_stone_pickaxe_needs_three_columns() {
        let cells = [
            (0, stack(4, 1)),
            (1, stack(4, 1)),
            (2, stack(280, 1)),
            (3, stack(280, 1)),
        ];
        assert_eq!(find(&grid(2, &cells), 2), None);
    }

    #[test]
    fn an_axe_matches_at_both_horizontal_offsets() {
        for left in 0..2 {
            let cells = [
                (left, stack(5, 1)),
                (left + 1, stack(5, 1)),
                (left + 3, stack(5, 1)),
                (left + 4, stack(280, 1)),
                (left + 7, stack(280, 1)),
            ];
            assert_eq!(find(&table(&cells), 3), Some(stack(271, 1)));
        }
    }

    #[test]
    fn an_axe_matches_mirrored() {
        let cells = [
            (0, stack(5, 1)),
            (1, stack(5, 1)),
            (3, stack(280, 1)),
            (4, stack(5, 1)),
            (6, stack(280, 1)),
        ];
        assert_eq!(find(&table(&cells), 3), Some(stack(271, 1)));
        let iron: Vec<(usize, ItemStack)> = cells
            .iter()
            .map(|&(index, ref s)| {
                (
                    index,
                    if s.item == 5 {
                        stack(265, 1)
                    } else {
                        s.clone()
                    },
                )
            })
            .collect();
        assert_eq!(find(&table(&iron), 3), Some(stack(258, 1)));
    }

    #[test]
    fn mirroring_is_left_right_only() {
        let cells = [
            (1, stack(280, 1)),
            (3, stack(5, 1)),
            (4, stack(280, 1)),
            (6, stack(5, 1)),
            (7, stack(5, 1)),
        ];
        assert_eq!(find(&table(&cells), 3), None);
    }

    #[test]
    fn an_extra_cell_outside_the_pattern_blocks_the_match() {
        let cells = [
            (0, stack(4, 1)),
            (1, stack(4, 1)),
            (2, stack(4, 1)),
            (4, stack(280, 1)),
            (7, stack(280, 1)),
            (8, stack(4, 1)),
        ];
        assert_eq!(find(&table(&cells), 3), None);
    }

    #[test]
    fn a_pattern_cell_may_not_be_empty() {
        let cells = [
            (0, stack(4, 1)),
            (2, stack(4, 1)),
            (4, stack(280, 1)),
            (7, stack(280, 1)),
        ];
        assert_eq!(find(&table(&cells), 3), None);
    }

    #[test]
    fn exact_damage_inputs_reject_other_metadata() {
        let cells = [
            (0, stack(4, 1)),
            (1, stack(4, 1)),
            (2, stack(4, 1)),
            (4, meta(280, 1)),
            (7, stack(280, 1)),
        ];
        assert_eq!(find(&table(&cells), 3), None);
    }

    #[test]
    fn a_book_is_shapeless() {
        let cells = [
            (0, stack(339, 1)),
            (4, stack(339, 1)),
            (8, stack(339, 1)),
            (2, stack(334, 1)),
        ];
        assert_eq!(find(&table(&cells), 3), Some(stack(340, 1)));
        let packed = [
            (0, stack(339, 1)),
            (1, stack(334, 1)),
            (2, stack(339, 1)),
            (3, stack(339, 1)),
        ];
        assert_eq!(find(&grid(2, &packed), 2), Some(stack(340, 1)));
    }

    #[test]
    fn shapeless_counts_one_item_per_cell() {
        let cells = [
            (0, stack(339, 7)),
            (1, stack(339, 1)),
            (2, stack(339, 1)),
            (3, stack(334, 1)),
        ];
        assert_eq!(find(&grid(2, &cells), 2), Some(stack(340, 1)));
    }

    #[test]
    fn shapeless_needs_every_input_and_no_extra_cell() {
        let short = [(0, stack(339, 1)), (1, stack(339, 1)), (2, stack(334, 1))];
        assert_eq!(find(&grid(2, &short), 2), None);
        let extra = [
            (0, stack(339, 1)),
            (1, stack(339, 1)),
            (2, stack(339, 1)),
            (3, stack(334, 1)),
            (4, stack(334, 1)),
        ];
        assert_eq!(find(&table(&extra), 3), None);
    }

    #[test]
    fn shapeless_dye_mixing() {
        let cells = [(0, meta(351, 4)), (3, meta(351, 15))];
        assert_eq!(find(&grid(2, &cells), 2), Some(ItemStack::new(351, 2, 12)));
    }

    #[test]
    fn an_empty_grid_has_no_result() {
        assert_eq!(find(&grid(2, &[]), 2), None);
        assert_eq!(find(&grid(3, &[]), 3), None);
    }

    #[test]
    fn unrelated_items_have_no_result() {
        let cells = [(0, stack(3, 1)), (1, stack(264, 1)), (3, stack(12, 1))];
        assert_eq!(find(&grid(2, &cells), 2), None);
    }

    #[test]
    fn repair_adds_the_remaining_durability_and_a_bonus() {
        let cells = [(0, meta(257, 200)), (3, meta(257, 200))];
        assert_eq!(find(&grid(2, &cells), 2), Some(ItemStack::new(257, 1, 138)));
    }

    #[test]
    fn repair_never_goes_below_zero_damage() {
        let cells = [(0, meta(257, 10)), (1, meta(257, 10))];
        assert_eq!(find(&grid(2, &cells), 2), Some(stack(257, 1)));
    }

    #[test]
    fn repair_works_for_armour_and_in_the_table() {
        let cells = [(2, meta(298, 40)), (6, meta(298, 40))];
        assert_eq!(find(&table(&cells), 3), Some(ItemStack::new(298, 1, 23)));
    }

    #[test]
    fn repair_needs_two_single_items_of_one_kind() {
        let three = [
            (0, meta(257, 200)),
            (1, meta(257, 200)),
            (2, meta(257, 200)),
        ];
        assert_eq!(find(&grid(3, &three), 3), None);
        let mixed = [(0, meta(257, 200)), (1, meta(274, 100))];
        assert_eq!(find(&grid(2, &mixed), 2), None);
        let stacked = [(0, ItemStack::new(257, 2, 200)), (1, meta(257, 200))];
        assert_eq!(find(&grid(2, &stacked), 2), None);
        let plain = [(0, stack(3, 1)), (1, stack(3, 1))];
        assert_eq!(find(&grid(2, &plain), 2), None);
    }

    #[test]
    fn two_stone_blocks_are_a_pressure_plate_not_a_repair() {
        let cells = [(0, stack(1, 1)), (1, stack(1, 1))];
        assert_eq!(find(&grid(2, &cells), 2), Some(stack(70, 1)));
    }

    #[test]
    fn a_repaired_item_loses_its_enchantments() {
        let mut enchanted = meta(257, 200);
        enchanted
            .enchantments
            .push(Enchantment { id: 32, level: 3 });
        enchanted.tag_hash = 7;
        let cells = [(0, enchanted), (1, meta(257, 200))];
        let found = find(&grid(2, &cells), 2).unwrap();
        assert_eq!(found, ItemStack::new(257, 1, 138));
        assert!(found.enchantments.is_empty());
        assert_eq!(found.tag_hash, 0);
        assert!(found.raw_tag.is_none());
    }

    #[test]
    fn map_cloning_copies_the_map_damage() {
        let cells = [(0, meta(358, 7)), (1, stack(395, 1)), (4, stack(395, 1))];
        assert_eq!(find(&table(&cells), 3), Some(ItemStack::new(358, 3, 7)));
        let pair = [(0, meta(358, 2)), (3, stack(395, 1))];
        assert_eq!(find(&grid(2, &pair), 2), Some(ItemStack::new(358, 2, 2)));
    }

    #[test]
    fn map_cloning_needs_one_filled_and_one_empty_map() {
        let alone = [(0, meta(358, 7))];
        assert_eq!(find(&grid(2, &alone), 2), None);
        let two_filled = [(0, meta(358, 7)), (1, meta(358, 7)), (2, stack(395, 1))];
        assert_eq!(find(&grid(3, &two_filled), 3), None);
        let impure = [(0, meta(358, 7)), (1, stack(395, 1)), (2, stack(339, 1))];
        assert_eq!(find(&grid(3, &impure), 3), None);
    }

    #[test]
    fn every_shaped_recipe_matches_its_own_pattern() {
        for (index, recipe) in RECIPES.iter().enumerate() {
            let Recipe::Shaped {
                width,
                height,
                inputs,
                output,
            } = recipe
            else {
                continue;
            };
            if output.count == 0 {
                continue;
            }
            let width = usize::from(*width);
            let height = usize::from(*height);
            for left in 0..=SCAN - width {
                for top in 0..=SCAN - height {
                    let cells: Vec<(usize, ItemStack)> = inputs
                        .iter()
                        .enumerate()
                        .filter_map(|(at, input)| {
                            let input = (*input)?;
                            let damage = if input.damage == ANY_DAMAGE {
                                0
                            } else {
                                input.damage
                            };
                            Some((
                                left + at % width + (top + at / width) * 3,
                                ItemStack::new(input.item, 1, damage),
                            ))
                        })
                        .collect();
                    assert_eq!(
                        find(&grid(3, &cells), 3),
                        Some(produced(output)),
                        "recipe {index} at ({left}, {top})"
                    );
                }
            }
        }
    }

    #[test]
    fn every_shapeless_recipe_matches_its_own_inputs() {
        for (index, recipe) in RECIPES.iter().enumerate() {
            let Recipe::Shapeless { inputs, output } = recipe else {
                continue;
            };
            if output.count == 0 {
                continue;
            }
            let cells: Vec<(usize, ItemStack)> = inputs
                .iter()
                .enumerate()
                .map(|(at, input)| {
                    let damage = if input.damage == ANY_DAMAGE {
                        0
                    } else {
                        input.damage
                    };
                    (at, ItemStack::new(input.item, 1, damage))
                })
                .collect();
            assert_eq!(
                find(&grid(3, &cells), 3),
                Some(produced(output)),
                "recipe {index}"
            );
        }
    }

    #[test]
    fn tag_bearing_specials_are_predicted_with_their_tags() {
        let dyed = [(0, stack(298, 1)), (1, meta(351, 1))];
        assert!(find(&grid(2, &dyed), 2).is_some_and(|out| out.dye.is_some()));
        let cloned_book = [(0, stack(387, 1)), (1, stack(386, 1))];
        assert!(find(&grid(2, &cloned_book), 2).is_some_and(|out| out.item == 387));
        let banners = [(0, meta(425, 4)), (1, meta(425, 15))];
        assert_eq!(find(&grid(2, &banners), 2), None);
        let rocket = [(0, stack(289, 1)), (1, stack(339, 1)), (2, meta(351, 1))];
        assert_eq!(find(&grid(3, &rocket), 3), None);
    }

    #[test]
    fn map_extending_copies_the_map_with_the_scaling_flag() {
        let mut cells: Vec<(usize, ItemStack)> = (0..9)
            .filter(|&at| at != 4)
            .map(|at| (at, stack(339, 1)))
            .collect();
        cells.push((4, meta(358, 3)));
        let found = find(&table(&cells), 3).unwrap();
        assert_eq!((found.item, found.damage, found.count), (358, 3, 1));
        assert!(found.raw_tag.is_some());
    }
}
