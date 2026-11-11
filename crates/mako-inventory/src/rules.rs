use mako_world::ItemStack;

pub fn is_fuel(stack: &ItemStack) -> bool {
    matches!(
        stack.item,
        5 | 6
            | 17
            | 25
            | 47
            | 53
            | 54
            | 58
            | 72
            | 84
            | 85
            | 96
            | 107
            | 126
            | 134..=136
            | 146
            | 151
            | 162..=164
            | 173
            | 183..=192
            | 263
            | 268..=271
            | 280
            | 290
            | 324
            | 327
            | 369
            | 427..=431
    )
}

pub fn is_smeltable(stack: &ItemStack) -> bool {
    match stack.item {
        349 => stack.damage <= 1,
        4 | 12 | 14 | 15 | 16 | 17 | 21 | 56 | 73 | 81 | 82 | 87 | 129 | 153 | 162 | 319 | 337
        | 363 | 365 | 392 | 411 | 423 => true,
        98 => stack.damage == 0,
        _ => false,
    }
}

pub fn is_potion_ingredient(stack: &ItemStack) -> bool {
    match stack.item {
        289 | 331 | 348 | 353 | 370 | 372 | 375 | 376 | 377 | 378 | 382 | 396 | 414 => true,
        349 => stack.damage == 3,
        _ => false,
    }
}
