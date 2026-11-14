use mako_protocol::nbt::Nbt;
use mako_world::ItemStack;

use crate::crafting::find;
use crate::crafting_special::*;

const DYE: u16 = 351;
const PAPER: u16 = 339;
const GUNPOWDER: u16 = 289;
const FEATHER: u16 = 288;
const FIRE_CHARGE: u16 = 385;
const DIAMOND: u16 = 264;
const SKULL: u16 = 397;
const BANNER: u16 = 425;
const FILLED_MAP: u16 = 358;
const WRITTEN_BOOK: u16 = 387;
const WRITABLE_BOOK: u16 = 386;

fn plain(item: u16, damage: i16) -> ItemStack {
    ItemStack::new(item, 1, damage)
}

fn table(cells: &[(usize, ItemStack)]) -> Vec<Option<ItemStack>> {
    let mut out = vec![None; 9];
    for (index, stack) in cells {
        out[*index] = Some(stack.clone());
    }
    out
}

fn explosion_of(stack: &ItemStack) -> Vec<(String, Nbt)> {
    let tag = tag_entries(stack);
    match tag.into_iter().find(|(k, _)| k == "Explosion") {
        Some((_, Nbt::Compound(inner))) => inner,
        _ => panic!("no explosion"),
    }
}

fn banner(base: i16, patterns: &[(&str, i32)]) -> ItemStack {
    let list = patterns
        .iter()
        .map(|(code, color)| {
            Nbt::Compound(vec![
                ("Pattern".into(), Nbt::String((*code).into())),
                ("Color".into(), Nbt::Int(*color)),
            ])
        })
        .collect();
    let tag = if patterns.is_empty() {
        Vec::new()
    } else {
        vec![(
            "BlockEntityTag".to_owned(),
            Nbt::Compound(vec![("Patterns".into(), Nbt::List(list))]),
        )]
    };
    build(BANNER, 1, base, tag).unwrap()
}

fn written(generation: Option<i32>) -> ItemStack {
    let mut tag = vec![("title".to_owned(), Nbt::String("T".into()))];
    if let Some(generation) = generation {
        tag.push(("generation".to_owned(), Nbt::Int(generation)));
    }
    build(WRITTEN_BOOK, 1, 0, tag).unwrap()
}

#[test]
fn dyeing_leather_with_one_dye_gives_the_dye_colour() {
    let cells = [(0, plain(298, 0)), (1, plain(DYE, 1))];
    let found = find(&table(&cells), 3).unwrap();
    assert_eq!(found.item, 298);
    let (r, g, b) = (
        (0.6f32 * 255.0) as u32,
        (0.2f32 * 255.0) as u32,
        (0.2f32 * 255.0) as u32,
    );
    assert_eq!(found.dye, Some((r << 16) + (g << 8) + b));
}

#[test]
fn dyeing_leather_needs_one_armour_piece_and_only_dyes() {
    let two = [(0, plain(298, 0)), (1, plain(299, 0)), (2, plain(DYE, 1))];
    assert_eq!(armor_dye(&table(&two)), None);
    let stray = [(0, plain(298, 0)), (1, plain(DYE, 1)), (2, plain(280, 0))];
    assert_eq!(armor_dye(&table(&stray)), None);
    assert_eq!(armor_dye(&table(&[(0, plain(298, 0))])), None);
}

#[test]
fn a_firework_star_takes_colours_shape_and_effects() {
    let cells = [
        (0, plain(GUNPOWDER, 0)),
        (1, plain(DYE, 1)),
        (2, plain(DYE, 4)),
        (3, plain(FEATHER, 0)),
        (4, plain(DIAMOND, 0)),
    ];
    let star = find(&table(&cells), 3).unwrap();
    assert_eq!(star.item, 402);
    let explosion = explosion_of(&star);
    let get = |key: &str| {
        explosion
            .iter()
            .find(|(k, _)| k == key)
            .map(|e| e.1.clone())
    };
    assert_eq!(get("Type"), Some(Nbt::Byte(4)));
    assert_eq!(get("Trail"), Some(Nbt::Byte(1)));
    assert_eq!(get("Colors"), Some(Nbt::Ints(vec![11_743_532, 2_437_522])));
    assert_eq!(get("Flicker"), None);
}

#[test]
fn two_shape_items_spoil_a_firework_star() {
    let cells = [
        (0, plain(GUNPOWDER, 0)),
        (1, plain(DYE, 1)),
        (2, plain(FEATHER, 0)),
        (3, plain(FIRE_CHARGE, 0)),
    ];
    assert_eq!(firework(&table(&cells)), None);
}

#[test]
fn a_rocket_flies_as_far_as_it_has_gunpowder_and_carries_the_stars() {
    let star = find(&table(&[(0, plain(GUNPOWDER, 0)), (1, plain(DYE, 1))]), 3).unwrap();
    let cells = [
        (0, plain(PAPER, 0)),
        (1, plain(GUNPOWDER, 0)),
        (2, plain(GUNPOWDER, 0)),
        (3, star),
    ];
    let rocket = find(&table(&cells), 3).unwrap();
    assert_eq!((rocket.item, rocket.count), (401, 3));
    let tag = tag_entries(&rocket);
    let Some((_, Nbt::Compound(fireworks))) = tag.iter().find(|(k, _)| k == "Fireworks") else {
        panic!("no fireworks");
    };
    assert_eq!(fireworks[0].1, Nbt::Byte(2));
    assert_eq!(fireworks[1].1.as_list().unwrap().len(), 1);
    let four = [
        (0, plain(PAPER, 0)),
        (1, plain(GUNPOWDER, 0)),
        (2, plain(GUNPOWDER, 0)),
        (3, plain(GUNPOWDER, 0)),
        (4, plain(GUNPOWDER, 0)),
    ];
    assert_eq!(firework(&table(&four)), None);
}

#[test]
fn dyes_add_fade_colours_to_a_star() {
    let star = find(&table(&[(0, plain(GUNPOWDER, 0)), (1, plain(DYE, 1))]), 3).unwrap();
    let faded = firework(&table(&[(0, star), (1, plain(DYE, 4))])).unwrap();
    let explosion = explosion_of(&faded);
    assert!(
        explosion
            .iter()
            .any(|(k, v)| k == "FadeColors" && *v == Nbt::Ints(vec![2_437_522]))
    );
    assert!(explosion.iter().any(|(k, _)| k == "Colors"));
}

#[test]
fn a_dye_pattern_is_added_to_the_banner() {
    let cells = [
        (3, plain(DYE, 1)),
        (4, plain(DYE, 1)),
        (5, plain(DYE, 1)),
        (0, banner(15, &[])),
    ];
    assert_eq!(find(&table(&cells), 3).unwrap(), banner(15, &[("ms", 1)]));
}

#[test]
fn the_banner_may_sit_in_any_empty_cell_and_keeps_its_patterns() {
    let cells = [(4, plain(DYE, 2)), (8, banner(0, &[("bs", 1)]))];
    assert_eq!(
        find(&table(&cells), 3).unwrap(),
        banner(0, &[("bs", 1), ("mc", 2)])
    );
    let on_dye = [(4, plain(DYE, 2)), (3, banner(0, &[]))];
    assert!(banner_pattern(&table(&on_dye), 3).is_some());
    let wrong = [(4, plain(DYE, 2)), (0, plain(DYE, 2)), (8, banner(0, &[]))];
    assert_eq!(banner_pattern(&table(&wrong), 3), None);
}

#[test]
fn mixed_dyes_and_full_banners_are_refused() {
    let mixed = [
        (3, plain(DYE, 1)),
        (4, plain(DYE, 2)),
        (5, plain(DYE, 1)),
        (0, banner(0, &[])),
    ];
    assert_eq!(banner_pattern(&table(&mixed), 3), None);
    let full = banner(0, &[("bs", 1); 6]);
    let cells = [(4, plain(DYE, 1)), (0, full)];
    assert_eq!(banner_pattern(&table(&cells), 3), None);
}

#[test]
fn item_patterns_need_the_item_a_dye_and_a_banner() {
    let cells = [
        (0, banner(0, &[])),
        (1, plain(SKULL, 4)),
        (2, plain(DYE, 10)),
    ];
    assert_eq!(
        banner_pattern(&table(&cells), 3),
        Some(banner(0, &[("cre", 10)]))
    );
    let no_dye = [(0, banner(0, &[])), (1, plain(SKULL, 4))];
    assert_eq!(banner_pattern(&table(&no_dye), 3), None);
}

#[test]
fn copying_a_banner_keeps_the_original() {
    let source = banner(4, &[("cr", 1)]);
    let cells = [(0, source.clone()), (1, banner(4, &[]))];
    assert_eq!(banner_copy(&table(&cells)), Some(source));
    assert_eq!(kept_cell(&table(&cells)), Some(0));
    let other_base = [(0, banner(4, &[("cr", 1)])), (1, banner(5, &[]))];
    assert_eq!(banner_copy(&table(&other_base)), None);
    let both = [(0, banner(4, &[("cr", 1)])), (1, banner(4, &[("bs", 1)]))];
    assert_eq!(banner_copy(&table(&both)), None);
}

#[test]
fn cloning_a_book_counts_one_copy_per_writable_book() {
    let cells = [
        (0, written(None)),
        (1, plain(WRITABLE_BOOK, 0)),
        (2, plain(WRITABLE_BOOK, 0)),
    ];
    let found = find(&table(&cells), 3).unwrap();
    assert_eq!((found.item, found.count), (WRITTEN_BOOK, 2));
    let tag = tag_entries(&found);
    assert!(tag.contains(&("generation".to_owned(), Nbt::Int(1))));
    assert_eq!(kept_cell(&table(&cells)), Some(0));
}

#[test]
fn a_copy_of_a_copy_cannot_be_cloned() {
    let cells = [(0, written(Some(2))), (1, plain(WRITABLE_BOOK, 0))];
    assert_eq!(book_cloning(&table(&cells)), None);
    let again = [(0, written(Some(1))), (1, plain(WRITABLE_BOOK, 0))];
    let tag = tag_entries(&book_cloning(&table(&again)).unwrap());
    assert!(tag.contains(&("generation".to_owned(), Nbt::Int(2))));
}

#[test]
fn a_ring_of_paper_extends_a_map() {
    let mut cells: Vec<(usize, ItemStack)> = (0..9).map(|i| (i, plain(PAPER, 0))).collect();
    cells[4] = (4, plain(FILLED_MAP, 3));
    let found = find(&table(&cells), 3).unwrap();
    assert_eq!((found.item, found.damage, found.count), (FILLED_MAP, 3, 1));
    assert_eq!(
        tag_entries(&found),
        vec![("map_is_scaling".to_owned(), Nbt::Byte(1))]
    );
}
