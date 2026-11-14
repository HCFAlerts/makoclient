use crate::crafting::{Input, Output, Recipe, Special};

pub const RECIPES: &[Recipe] = &[
    Recipe::Special(Special::ArmorDye),
    Recipe::Special(Special::Firework),
    Recipe::Special(Special::BannerCopy),
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 270,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 274,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 257,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 278,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 285,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 287,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 287,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 287,
                damage: 0,
            }),
        ],
        output: Output {
            item: 261,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
        ],
        output: Output {
            item: 41,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 42,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
        ],
        output: Output {
            item: 57,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 388,
                damage: 0,
            }),
            Some(Input {
                item: 388,
                damage: 0,
            }),
            Some(Input {
                item: 388,
                damage: 0,
            }),
            Some(Input {
                item: 388,
                damage: 0,
            }),
            Some(Input {
                item: 388,
                damage: 0,
            }),
            Some(Input {
                item: 388,
                damage: 0,
            }),
            Some(Input {
                item: 388,
                damage: 0,
            }),
            Some(Input {
                item: 388,
                damage: 0,
            }),
            Some(Input {
                item: 388,
                damage: 0,
            }),
        ],
        output: Output {
            item: 133,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 351,
                damage: 4,
            }),
            Some(Input {
                item: 351,
                damage: 4,
            }),
            Some(Input {
                item: 351,
                damage: 4,
            }),
            Some(Input {
                item: 351,
                damage: 4,
            }),
            Some(Input {
                item: 351,
                damage: 4,
            }),
            Some(Input {
                item: 351,
                damage: 4,
            }),
            Some(Input {
                item: 351,
                damage: 4,
            }),
            Some(Input {
                item: 351,
                damage: 4,
            }),
            Some(Input {
                item: 351,
                damage: 4,
            }),
        ],
        output: Output {
            item: 22,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
        ],
        output: Output {
            item: 152,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 263,
                damage: 0,
            }),
            Some(Input {
                item: 263,
                damage: 0,
            }),
            Some(Input {
                item: 263,
                damage: 0,
            }),
            Some(Input {
                item: 263,
                damage: 0,
            }),
            Some(Input {
                item: 263,
                damage: 0,
            }),
            Some(Input {
                item: 263,
                damage: 0,
            }),
            Some(Input {
                item: 263,
                damage: 0,
            }),
            Some(Input {
                item: 263,
                damage: 0,
            }),
            Some(Input {
                item: 263,
                damage: 0,
            }),
        ],
        output: Output {
            item: 173,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
        ],
        output: Output {
            item: 170,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 341,
                damage: 0,
            }),
            Some(Input {
                item: 341,
                damage: 0,
            }),
            Some(Input {
                item: 341,
                damage: 0,
            }),
            Some(Input {
                item: 341,
                damage: 0,
            }),
            Some(Input {
                item: 341,
                damage: 0,
            }),
            Some(Input {
                item: 341,
                damage: 0,
            }),
            Some(Input {
                item: 341,
                damage: 0,
            }),
            Some(Input {
                item: 341,
                damage: 0,
            }),
            Some(Input {
                item: 341,
                damage: 0,
            }),
        ],
        output: Output {
            item: 165,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
        ],
        output: Output {
            item: 266,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            None,
            Some(Input {
                item: 412,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 391,
                damage: 0,
            }),
            Some(Input {
                item: 393,
                damage: 0,
            }),
            Some(Input {
                item: 39,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 281,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 413,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            None,
            Some(Input {
                item: 412,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 391,
                damage: 0,
            }),
            Some(Input {
                item: 393,
                damage: 0,
            }),
            Some(Input {
                item: 40,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 281,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 413,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 360,
                damage: 0,
            }),
            Some(Input {
                item: 360,
                damage: 0,
            }),
            Some(Input {
                item: 360,
                damage: 0,
            }),
            Some(Input {
                item: 360,
                damage: 0,
            }),
            Some(Input {
                item: 360,
                damage: 0,
            }),
            Some(Input {
                item: 360,
                damage: 0,
            }),
            Some(Input {
                item: 360,
                damage: 0,
            }),
            Some(Input {
                item: 360,
                damage: 0,
            }),
            Some(Input {
                item: 360,
                damage: 0,
            }),
        ],
        output: Output {
            item: 103,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 54,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 49,
                damage: 32767,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
            Some(Input {
                item: 381,
                damage: 0,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 130,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 61,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            None,
            Some(Input {
                item: 331,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 89,
                damage: 32767,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 331,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 123,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 399,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 138,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
        ],
        output: Output {
            item: 168,
            count: 1,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
        ],
        output: Output {
            item: 168,
            count: 1,
            damage: 2,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 410,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 410,
                damage: 0,
            }),
            Some(Input {
                item: 410,
                damage: 0,
            }),
            Some(Input {
                item: 410,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 410,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
        ],
        output: Output {
            item: 169,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 334,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
        ],
        output: Output {
            item: 299,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 334,
                damage: 0,
            }),
        ],
        output: Output {
            item: 300,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 307,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 308,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 264,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
        ],
        output: Output {
            item: 311,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 264,
                damage: 0,
            }),
        ],
        output: Output {
            item: 312,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
        ],
        output: Output {
            item: 315,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 266,
                damage: 0,
            }),
        ],
        output: Output {
            item: 316,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 15,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 15,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 1,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 14,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 1,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 14,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 2,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 13,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 2,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 13,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 3,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 12,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 3,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 12,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 4,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 11,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 4,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 11,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 5,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 10,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 5,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 10,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 6,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 9,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 6,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 9,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 7,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 8,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 7,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 8,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 8,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 7,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 8,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 7,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 9,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 6,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 9,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 6,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 10,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 5,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 10,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 5,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 11,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 4,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 11,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 4,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 12,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 3,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 12,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 3,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 13,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 2,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 13,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 2,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 14,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 14,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 15,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
            Some(Input {
                item: 172,
                damage: 0,
            }),
        ],
        output: Output {
            item: 159,
            count: 8,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 15,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
            Some(Input {
                item: 20,
                damage: 0,
            }),
        ],
        output: Output {
            item: 95,
            count: 8,
            damage: 0,
        },
    },
    Recipe::Special(Special::BookCloning),
    Recipe::Special(Special::MapCloning),
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 358,
                damage: 32767,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
        ],
        output: Output {
            item: 395,
            count: 0,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 0,
            }),
            Some(Input {
                item: 35,
                damage: 0,
            }),
            Some(Input {
                item: 35,
                damage: 0,
            }),
            Some(Input {
                item: 35,
                damage: 0,
            }),
            Some(Input {
                item: 35,
                damage: 0,
            }),
            Some(Input {
                item: 35,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 15,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 1,
            }),
            Some(Input {
                item: 35,
                damage: 1,
            }),
            Some(Input {
                item: 35,
                damage: 1,
            }),
            Some(Input {
                item: 35,
                damage: 1,
            }),
            Some(Input {
                item: 35,
                damage: 1,
            }),
            Some(Input {
                item: 35,
                damage: 1,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 14,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 2,
            }),
            Some(Input {
                item: 35,
                damage: 2,
            }),
            Some(Input {
                item: 35,
                damage: 2,
            }),
            Some(Input {
                item: 35,
                damage: 2,
            }),
            Some(Input {
                item: 35,
                damage: 2,
            }),
            Some(Input {
                item: 35,
                damage: 2,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 13,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 3,
            }),
            Some(Input {
                item: 35,
                damage: 3,
            }),
            Some(Input {
                item: 35,
                damage: 3,
            }),
            Some(Input {
                item: 35,
                damage: 3,
            }),
            Some(Input {
                item: 35,
                damage: 3,
            }),
            Some(Input {
                item: 35,
                damage: 3,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 12,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 4,
            }),
            Some(Input {
                item: 35,
                damage: 4,
            }),
            Some(Input {
                item: 35,
                damage: 4,
            }),
            Some(Input {
                item: 35,
                damage: 4,
            }),
            Some(Input {
                item: 35,
                damage: 4,
            }),
            Some(Input {
                item: 35,
                damage: 4,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 11,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 5,
            }),
            Some(Input {
                item: 35,
                damage: 5,
            }),
            Some(Input {
                item: 35,
                damage: 5,
            }),
            Some(Input {
                item: 35,
                damage: 5,
            }),
            Some(Input {
                item: 35,
                damage: 5,
            }),
            Some(Input {
                item: 35,
                damage: 5,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 10,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 6,
            }),
            Some(Input {
                item: 35,
                damage: 6,
            }),
            Some(Input {
                item: 35,
                damage: 6,
            }),
            Some(Input {
                item: 35,
                damage: 6,
            }),
            Some(Input {
                item: 35,
                damage: 6,
            }),
            Some(Input {
                item: 35,
                damage: 6,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 9,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 7,
            }),
            Some(Input {
                item: 35,
                damage: 7,
            }),
            Some(Input {
                item: 35,
                damage: 7,
            }),
            Some(Input {
                item: 35,
                damage: 7,
            }),
            Some(Input {
                item: 35,
                damage: 7,
            }),
            Some(Input {
                item: 35,
                damage: 7,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 8,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 8,
            }),
            Some(Input {
                item: 35,
                damage: 8,
            }),
            Some(Input {
                item: 35,
                damage: 8,
            }),
            Some(Input {
                item: 35,
                damage: 8,
            }),
            Some(Input {
                item: 35,
                damage: 8,
            }),
            Some(Input {
                item: 35,
                damage: 8,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 7,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 9,
            }),
            Some(Input {
                item: 35,
                damage: 9,
            }),
            Some(Input {
                item: 35,
                damage: 9,
            }),
            Some(Input {
                item: 35,
                damage: 9,
            }),
            Some(Input {
                item: 35,
                damage: 9,
            }),
            Some(Input {
                item: 35,
                damage: 9,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 6,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 10,
            }),
            Some(Input {
                item: 35,
                damage: 10,
            }),
            Some(Input {
                item: 35,
                damage: 10,
            }),
            Some(Input {
                item: 35,
                damage: 10,
            }),
            Some(Input {
                item: 35,
                damage: 10,
            }),
            Some(Input {
                item: 35,
                damage: 10,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 5,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 11,
            }),
            Some(Input {
                item: 35,
                damage: 11,
            }),
            Some(Input {
                item: 35,
                damage: 11,
            }),
            Some(Input {
                item: 35,
                damage: 11,
            }),
            Some(Input {
                item: 35,
                damage: 11,
            }),
            Some(Input {
                item: 35,
                damage: 11,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 4,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 12,
            }),
            Some(Input {
                item: 35,
                damage: 12,
            }),
            Some(Input {
                item: 35,
                damage: 12,
            }),
            Some(Input {
                item: 35,
                damage: 12,
            }),
            Some(Input {
                item: 35,
                damage: 12,
            }),
            Some(Input {
                item: 35,
                damage: 12,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 3,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 13,
            }),
            Some(Input {
                item: 35,
                damage: 13,
            }),
            Some(Input {
                item: 35,
                damage: 13,
            }),
            Some(Input {
                item: 35,
                damage: 13,
            }),
            Some(Input {
                item: 35,
                damage: 13,
            }),
            Some(Input {
                item: 35,
                damage: 13,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 2,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 14,
            }),
            Some(Input {
                item: 35,
                damage: 14,
            }),
            Some(Input {
                item: 35,
                damage: 14,
            }),
            Some(Input {
                item: 35,
                damage: 14,
            }),
            Some(Input {
                item: 35,
                damage: 14,
            }),
            Some(Input {
                item: 35,
                damage: 14,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 15,
            }),
            Some(Input {
                item: 35,
                damage: 15,
            }),
            Some(Input {
                item: 35,
                damage: 15,
            }),
            Some(Input {
                item: 35,
                damage: 15,
            }),
            Some(Input {
                item: 35,
                damage: 15,
            }),
            Some(Input {
                item: 35,
                damage: 15,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 425,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 84,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 287,
                damage: 0,
            }),
            Some(Input {
                item: 287,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 287,
                damage: 0,
            }),
            Some(Input {
                item: 341,
                damage: 0,
            }),
            None,
            None,
            None,
            Some(Input {
                item: 287,
                damage: 0,
            }),
        ],
        output: Output {
            item: 420,
            count: 2,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 25,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 340,
                damage: 0,
            }),
            Some(Input {
                item: 340,
                damage: 0,
            }),
            Some(Input {
                item: 340,
                damage: 0,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 47,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 289,
                damage: 0,
            }),
            Some(Input {
                item: 12,
                damage: 32767,
            }),
            Some(Input {
                item: 289,
                damage: 0,
            }),
            Some(Input {
                item: 12,
                damage: 32767,
            }),
            Some(Input {
                item: 289,
                damage: 0,
            }),
            Some(Input {
                item: 12,
                damage: 32767,
            }),
            Some(Input {
                item: 289,
                damage: 0,
            }),
            Some(Input {
                item: 12,
                damage: 32767,
            }),
            Some(Input {
                item: 289,
                damage: 0,
            }),
        ],
        output: Output {
            item: 46,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 65,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 323,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 335,
                damage: 0,
            }),
            Some(Input {
                item: 335,
                damage: 0,
            }),
            Some(Input {
                item: 335,
                damage: 0,
            }),
            Some(Input {
                item: 353,
                damage: 0,
            }),
            Some(Input {
                item: 344,
                damage: 0,
            }),
            Some(Input {
                item: 353,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
        ],
        output: Output {
            item: 354,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 66,
            count: 16,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
        ],
        output: Output {
            item: 27,
            count: 6,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 76,
                damage: 32767,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 157,
            count: 6,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 70,
                damage: 32767,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 28,
            count: 6,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 380,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input { item: 5, damage: 0 }),
            None,
            None,
            Some(Input { item: 5, damage: 0 }),
            Some(Input { item: 5, damage: 0 }),
            None,
            Some(Input { item: 5, damage: 0 }),
            Some(Input { item: 5, damage: 0 }),
            Some(Input { item: 5, damage: 0 }),
        ],
        output: Output {
            item: 53,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input { item: 5, damage: 2 }),
            None,
            None,
            Some(Input { item: 5, damage: 2 }),
            Some(Input { item: 5, damage: 2 }),
            None,
            Some(Input { item: 5, damage: 2 }),
            Some(Input { item: 5, damage: 2 }),
            Some(Input { item: 5, damage: 2 }),
        ],
        output: Output {
            item: 135,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input { item: 5, damage: 1 }),
            None,
            None,
            Some(Input { item: 5, damage: 1 }),
            Some(Input { item: 5, damage: 1 }),
            None,
            Some(Input { item: 5, damage: 1 }),
            Some(Input { item: 5, damage: 1 }),
            Some(Input { item: 5, damage: 1 }),
        ],
        output: Output {
            item: 134,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input { item: 5, damage: 3 }),
            None,
            None,
            Some(Input { item: 5, damage: 3 }),
            Some(Input { item: 5, damage: 3 }),
            None,
            Some(Input { item: 5, damage: 3 }),
            Some(Input { item: 5, damage: 3 }),
            Some(Input { item: 5, damage: 3 }),
        ],
        output: Output {
            item: 136,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input { item: 5, damage: 4 }),
            None,
            None,
            Some(Input { item: 5, damage: 4 }),
            Some(Input { item: 5, damage: 4 }),
            None,
            Some(Input { item: 5, damage: 4 }),
            Some(Input { item: 5, damage: 4 }),
            Some(Input { item: 5, damage: 4 }),
        ],
        output: Output {
            item: 163,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input { item: 5, damage: 5 }),
            None,
            None,
            Some(Input { item: 5, damage: 5 }),
            Some(Input { item: 5, damage: 5 }),
            None,
            Some(Input { item: 5, damage: 5 }),
            Some(Input { item: 5, damage: 5 }),
            Some(Input { item: 5, damage: 5 }),
        ],
        output: Output {
            item: 164,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            None,
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 287,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 287,
                damage: 0,
            }),
        ],
        output: Output {
            item: 346,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            None,
            None,
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 67,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 45,
                damage: 32767,
            }),
            None,
            None,
            Some(Input {
                item: 45,
                damage: 32767,
            }),
            Some(Input {
                item: 45,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 45,
                damage: 32767,
            }),
            Some(Input {
                item: 45,
                damage: 32767,
            }),
            Some(Input {
                item: 45,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 108,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 98,
                damage: 32767,
            }),
            None,
            None,
            Some(Input {
                item: 98,
                damage: 32767,
            }),
            Some(Input {
                item: 98,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 98,
                damage: 32767,
            }),
            Some(Input {
                item: 98,
                damage: 32767,
            }),
            Some(Input {
                item: 98,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 109,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 112,
                damage: 32767,
            }),
            None,
            None,
            Some(Input {
                item: 112,
                damage: 32767,
            }),
            Some(Input {
                item: 112,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 112,
                damage: 32767,
            }),
            Some(Input {
                item: 112,
                damage: 32767,
            }),
            Some(Input {
                item: 112,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 114,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 24,
                damage: 32767,
            }),
            None,
            None,
            Some(Input {
                item: 24,
                damage: 32767,
            }),
            Some(Input {
                item: 24,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 24,
                damage: 32767,
            }),
            Some(Input {
                item: 24,
                damage: 32767,
            }),
            Some(Input {
                item: 24,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 128,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 179,
                damage: 32767,
            }),
            None,
            None,
            Some(Input {
                item: 179,
                damage: 32767,
            }),
            Some(Input {
                item: 179,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 179,
                damage: 32767,
            }),
            Some(Input {
                item: 179,
                damage: 32767,
            }),
            Some(Input {
                item: 179,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 180,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 155,
                damage: 32767,
            }),
            None,
            None,
            Some(Input {
                item: 155,
                damage: 32767,
            }),
            Some(Input {
                item: 155,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 155,
                damage: 32767,
            }),
            Some(Input {
                item: 155,
                damage: 32767,
            }),
            Some(Input {
                item: 155,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 156,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 35,
                damage: 32767,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 321,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 389,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 260,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
        ],
        output: Output {
            item: 322,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 41,
                damage: 32767,
            }),
            Some(Input {
                item: 41,
                damage: 32767,
            }),
            Some(Input {
                item: 41,
                damage: 32767,
            }),
            Some(Input {
                item: 41,
                damage: 32767,
            }),
            Some(Input {
                item: 260,
                damage: 0,
            }),
            Some(Input {
                item: 41,
                damage: 32767,
            }),
            Some(Input {
                item: 41,
                damage: 32767,
            }),
            Some(Input {
                item: 41,
                damage: 32767,
            }),
            Some(Input {
                item: 41,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 322,
            count: 1,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 391,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
        ],
        output: Output {
            item: 396,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 360,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
            Some(Input {
                item: 371,
                damage: 0,
            }),
        ],
        output: Output {
            item: 382,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            None,
            Some(Input {
                item: 76,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 76,
                damage: 32767,
            }),
            Some(Input {
                item: 406,
                damage: 0,
            }),
            Some(Input {
                item: 76,
                damage: 32767,
            }),
            Some(Input { item: 1, damage: 0 }),
            Some(Input { item: 1, damage: 0 }),
            Some(Input { item: 1, damage: 0 }),
        ],
        output: Output {
            item: 404,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            None,
            Some(Input {
                item: 266,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 266,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 347,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 345,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 345,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
            Some(Input {
                item: 339,
                damage: 0,
            }),
        ],
        output: Output {
            item: 395,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 261,
                damage: 0,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 23,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 158,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 33,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            None,
            Some(Input {
                item: 340,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
            Some(Input {
                item: 49,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 116,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 42,
                damage: 32767,
            }),
            Some(Input {
                item: 42,
                damage: 32767,
            }),
            Some(Input {
                item: 42,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 145,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 406,
                damage: 0,
            }),
            Some(Input {
                item: 406,
                damage: 0,
            }),
            Some(Input {
                item: 406,
                damage: 0,
            }),
            Some(Input {
                item: 126,
                damage: 32767,
            }),
            Some(Input {
                item: 126,
                damage: 32767,
            }),
            Some(Input {
                item: 126,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 151,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 54,
                damage: 32767,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 154,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 3,
        inputs: &[
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 44,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 416,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 271,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 290,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 275,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 291,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 258,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 292,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 279,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 293,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 286,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 294,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 101,
            count: 16,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            Some(Input {
                item: 20,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 102,
            count: 16,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 334,
                damage: 0,
            }),
        ],
        output: Output {
            item: 298,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 334,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 334,
                damage: 0,
            }),
            Some(Input {
                item: 334,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 334,
                damage: 0,
            }),
        ],
        output: Output {
            item: 301,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 306,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 309,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 264,
                damage: 0,
            }),
        ],
        output: Output {
            item: 310,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 264,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 264,
                damage: 0,
            }),
        ],
        output: Output {
            item: 313,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 266,
                damage: 0,
            }),
        ],
        output: Output {
            item: 314,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 266,
                damage: 0,
            }),
        ],
        output: Output {
            item: 317,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 0,
            }),
            Some(Input {
                item: 95,
                damage: 0,
            }),
            Some(Input {
                item: 95,
                damage: 0,
            }),
            Some(Input {
                item: 95,
                damage: 0,
            }),
            Some(Input {
                item: 95,
                damage: 0,
            }),
            Some(Input {
                item: 95,
                damage: 0,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 1,
            }),
            Some(Input {
                item: 95,
                damage: 1,
            }),
            Some(Input {
                item: 95,
                damage: 1,
            }),
            Some(Input {
                item: 95,
                damage: 1,
            }),
            Some(Input {
                item: 95,
                damage: 1,
            }),
            Some(Input {
                item: 95,
                damage: 1,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 2,
            }),
            Some(Input {
                item: 95,
                damage: 2,
            }),
            Some(Input {
                item: 95,
                damage: 2,
            }),
            Some(Input {
                item: 95,
                damage: 2,
            }),
            Some(Input {
                item: 95,
                damage: 2,
            }),
            Some(Input {
                item: 95,
                damage: 2,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 2,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 3,
            }),
            Some(Input {
                item: 95,
                damage: 3,
            }),
            Some(Input {
                item: 95,
                damage: 3,
            }),
            Some(Input {
                item: 95,
                damage: 3,
            }),
            Some(Input {
                item: 95,
                damage: 3,
            }),
            Some(Input {
                item: 95,
                damage: 3,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 3,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 4,
            }),
            Some(Input {
                item: 95,
                damage: 4,
            }),
            Some(Input {
                item: 95,
                damage: 4,
            }),
            Some(Input {
                item: 95,
                damage: 4,
            }),
            Some(Input {
                item: 95,
                damage: 4,
            }),
            Some(Input {
                item: 95,
                damage: 4,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 4,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 5,
            }),
            Some(Input {
                item: 95,
                damage: 5,
            }),
            Some(Input {
                item: 95,
                damage: 5,
            }),
            Some(Input {
                item: 95,
                damage: 5,
            }),
            Some(Input {
                item: 95,
                damage: 5,
            }),
            Some(Input {
                item: 95,
                damage: 5,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 5,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 6,
            }),
            Some(Input {
                item: 95,
                damage: 6,
            }),
            Some(Input {
                item: 95,
                damage: 6,
            }),
            Some(Input {
                item: 95,
                damage: 6,
            }),
            Some(Input {
                item: 95,
                damage: 6,
            }),
            Some(Input {
                item: 95,
                damage: 6,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 6,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 7,
            }),
            Some(Input {
                item: 95,
                damage: 7,
            }),
            Some(Input {
                item: 95,
                damage: 7,
            }),
            Some(Input {
                item: 95,
                damage: 7,
            }),
            Some(Input {
                item: 95,
                damage: 7,
            }),
            Some(Input {
                item: 95,
                damage: 7,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 7,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 8,
            }),
            Some(Input {
                item: 95,
                damage: 8,
            }),
            Some(Input {
                item: 95,
                damage: 8,
            }),
            Some(Input {
                item: 95,
                damage: 8,
            }),
            Some(Input {
                item: 95,
                damage: 8,
            }),
            Some(Input {
                item: 95,
                damage: 8,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 8,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 9,
            }),
            Some(Input {
                item: 95,
                damage: 9,
            }),
            Some(Input {
                item: 95,
                damage: 9,
            }),
            Some(Input {
                item: 95,
                damage: 9,
            }),
            Some(Input {
                item: 95,
                damage: 9,
            }),
            Some(Input {
                item: 95,
                damage: 9,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 9,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 10,
            }),
            Some(Input {
                item: 95,
                damage: 10,
            }),
            Some(Input {
                item: 95,
                damage: 10,
            }),
            Some(Input {
                item: 95,
                damage: 10,
            }),
            Some(Input {
                item: 95,
                damage: 10,
            }),
            Some(Input {
                item: 95,
                damage: 10,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 10,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 11,
            }),
            Some(Input {
                item: 95,
                damage: 11,
            }),
            Some(Input {
                item: 95,
                damage: 11,
            }),
            Some(Input {
                item: 95,
                damage: 11,
            }),
            Some(Input {
                item: 95,
                damage: 11,
            }),
            Some(Input {
                item: 95,
                damage: 11,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 11,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 12,
            }),
            Some(Input {
                item: 95,
                damage: 12,
            }),
            Some(Input {
                item: 95,
                damage: 12,
            }),
            Some(Input {
                item: 95,
                damage: 12,
            }),
            Some(Input {
                item: 95,
                damage: 12,
            }),
            Some(Input {
                item: 95,
                damage: 12,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 12,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 13,
            }),
            Some(Input {
                item: 95,
                damage: 13,
            }),
            Some(Input {
                item: 95,
                damage: 13,
            }),
            Some(Input {
                item: 95,
                damage: 13,
            }),
            Some(Input {
                item: 95,
                damage: 13,
            }),
            Some(Input {
                item: 95,
                damage: 13,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 13,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 14,
            }),
            Some(Input {
                item: 95,
                damage: 14,
            }),
            Some(Input {
                item: 95,
                damage: 14,
            }),
            Some(Input {
                item: 95,
                damage: 14,
            }),
            Some(Input {
                item: 95,
                damage: 14,
            }),
            Some(Input {
                item: 95,
                damage: 14,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 14,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 95,
                damage: 15,
            }),
            Some(Input {
                item: 95,
                damage: 15,
            }),
            Some(Input {
                item: 95,
                damage: 15,
            }),
            Some(Input {
                item: 95,
                damage: 15,
            }),
            Some(Input {
                item: 95,
                damage: 15,
            }),
            Some(Input {
                item: 95,
                damage: 15,
            }),
        ],
        output: Output {
            item: 160,
            count: 16,
            damage: 15,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input { item: 5, damage: 0 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 0 }),
            Some(Input { item: 5, damage: 0 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 0 }),
        ],
        output: Output {
            item: 85,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input { item: 5, damage: 2 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 2 }),
            Some(Input { item: 5, damage: 2 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 2 }),
        ],
        output: Output {
            item: 189,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input { item: 5, damage: 1 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 1 }),
            Some(Input { item: 5, damage: 1 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 1 }),
        ],
        output: Output {
            item: 188,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input { item: 5, damage: 3 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 3 }),
            Some(Input { item: 5, damage: 3 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 3 }),
        ],
        output: Output {
            item: 190,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input { item: 5, damage: 4 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 4 }),
            Some(Input { item: 5, damage: 4 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 4 }),
        ],
        output: Output {
            item: 192,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input { item: 5, damage: 5 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 5 }),
            Some(Input { item: 5, damage: 5 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 5 }),
        ],
        output: Output {
            item: 191,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 139,
            count: 6,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 48,
                damage: 32767,
            }),
            Some(Input {
                item: 48,
                damage: 32767,
            }),
            Some(Input {
                item: 48,
                damage: 32767,
            }),
            Some(Input {
                item: 48,
                damage: 32767,
            }),
            Some(Input {
                item: 48,
                damage: 32767,
            }),
            Some(Input {
                item: 48,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 139,
            count: 6,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 112,
                damage: 32767,
            }),
            Some(Input {
                item: 112,
                damage: 32767,
            }),
            Some(Input {
                item: 112,
                damage: 32767,
            }),
            Some(Input {
                item: 112,
                damage: 32767,
            }),
            Some(Input {
                item: 112,
                damage: 32767,
            }),
            Some(Input {
                item: 112,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 113,
            count: 6,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 0 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 0 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 107,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 2 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 2 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 184,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 1 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 1 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 183,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 3 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 3 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 185,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 4 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 4 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 187,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 5 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input { item: 5, damage: 5 }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 186,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input { item: 5, damage: 0 }),
            Some(Input { item: 5, damage: 0 }),
            Some(Input { item: 5, damage: 0 }),
            Some(Input { item: 5, damage: 0 }),
            Some(Input { item: 5, damage: 0 }),
            Some(Input { item: 5, damage: 0 }),
        ],
        output: Output {
            item: 324,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input { item: 5, damage: 1 }),
            Some(Input { item: 5, damage: 1 }),
            Some(Input { item: 5, damage: 1 }),
            Some(Input { item: 5, damage: 1 }),
            Some(Input { item: 5, damage: 1 }),
            Some(Input { item: 5, damage: 1 }),
        ],
        output: Output {
            item: 427,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input { item: 5, damage: 2 }),
            Some(Input { item: 5, damage: 2 }),
            Some(Input { item: 5, damage: 2 }),
            Some(Input { item: 5, damage: 2 }),
            Some(Input { item: 5, damage: 2 }),
            Some(Input { item: 5, damage: 2 }),
        ],
        output: Output {
            item: 428,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input { item: 5, damage: 3 }),
            Some(Input { item: 5, damage: 3 }),
            Some(Input { item: 5, damage: 3 }),
            Some(Input { item: 5, damage: 3 }),
            Some(Input { item: 5, damage: 3 }),
            Some(Input { item: 5, damage: 3 }),
        ],
        output: Output {
            item: 429,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input { item: 5, damage: 4 }),
            Some(Input { item: 5, damage: 4 }),
            Some(Input { item: 5, damage: 4 }),
            Some(Input { item: 5, damage: 4 }),
            Some(Input { item: 5, damage: 4 }),
            Some(Input { item: 5, damage: 4 }),
        ],
        output: Output {
            item: 430,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input { item: 5, damage: 5 }),
            Some(Input { item: 5, damage: 5 }),
            Some(Input { item: 5, damage: 5 }),
            Some(Input { item: 5, damage: 5 }),
            Some(Input { item: 5, damage: 5 }),
            Some(Input { item: 5, damage: 5 }),
        ],
        output: Output {
            item: 431,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 96,
            count: 2,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 330,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            None,
        ],
        output: Output {
            item: 281,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 20,
                damage: 32767,
            }),
            None,
        ],
        output: Output {
            item: 374,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 328,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            None,
            Some(Input {
                item: 369,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 379,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            None,
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 333,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 325,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 336,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 336,
                damage: 0,
            }),
            None,
            Some(Input {
                item: 336,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 390,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 76,
                damage: 32767,
            }),
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 76,
                damage: 32767,
            }),
            Some(Input { item: 1, damage: 0 }),
            Some(Input { item: 1, damage: 0 }),
            Some(Input { item: 1, damage: 0 }),
        ],
        output: Output {
            item: 356,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 2,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 32767,
            }),
            Some(Input {
                item: 35,
                damage: 32767,
            }),
            Some(Input {
                item: 35,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 355,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            None,
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            None,
        ],
        output: Output {
            item: 359,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 58,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 12,
                damage: 0,
            }),
            Some(Input {
                item: 12,
                damage: 0,
            }),
            Some(Input {
                item: 12,
                damage: 0,
            }),
            Some(Input {
                item: 12,
                damage: 0,
            }),
        ],
        output: Output {
            item: 24,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 12,
                damage: 1,
            }),
            Some(Input {
                item: 12,
                damage: 1,
            }),
            Some(Input {
                item: 12,
                damage: 1,
            }),
            Some(Input {
                item: 12,
                damage: 1,
            }),
        ],
        output: Output {
            item: 179,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 24,
                damage: 0,
            }),
            Some(Input {
                item: 24,
                damage: 0,
            }),
            Some(Input {
                item: 24,
                damage: 0,
            }),
            Some(Input {
                item: 24,
                damage: 0,
            }),
        ],
        output: Output {
            item: 24,
            count: 4,
            damage: 2,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 179,
                damage: 0,
            }),
            Some(Input {
                item: 179,
                damage: 0,
            }),
            Some(Input {
                item: 179,
                damage: 0,
            }),
            Some(Input {
                item: 179,
                damage: 0,
            }),
        ],
        output: Output {
            item: 179,
            count: 4,
            damage: 2,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input { item: 1, damage: 0 }),
            Some(Input { item: 1, damage: 0 }),
            Some(Input { item: 1, damage: 0 }),
            Some(Input { item: 1, damage: 0 }),
        ],
        output: Output {
            item: 98,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 405,
                damage: 0,
            }),
            Some(Input {
                item: 405,
                damage: 0,
            }),
            Some(Input {
                item: 405,
                damage: 0,
            }),
            Some(Input {
                item: 405,
                damage: 0,
            }),
        ],
        output: Output {
            item: 112,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 406,
                damage: 0,
            }),
            Some(Input {
                item: 406,
                damage: 0,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 1,
            count: 2,
            damage: 3,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input { item: 3, damage: 0 }),
            Some(Input {
                item: 13,
                damage: 32767,
            }),
            Some(Input {
                item: 13,
                damage: 32767,
            }),
            Some(Input { item: 3, damage: 0 }),
        ],
        output: Output {
            item: 3,
            count: 4,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input { item: 1, damage: 3 }),
            Some(Input { item: 1, damage: 3 }),
            Some(Input { item: 1, damage: 3 }),
            Some(Input { item: 1, damage: 3 }),
        ],
        output: Output {
            item: 1,
            count: 4,
            damage: 4,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input { item: 1, damage: 1 }),
            Some(Input { item: 1, damage: 1 }),
            Some(Input { item: 1, damage: 1 }),
            Some(Input { item: 1, damage: 1 }),
        ],
        output: Output {
            item: 1,
            count: 4,
            damage: 2,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input { item: 1, damage: 5 }),
            Some(Input { item: 1, damage: 5 }),
            Some(Input { item: 1, damage: 5 }),
            Some(Input { item: 1, damage: 5 }),
        ],
        output: Output {
            item: 1,
            count: 4,
            damage: 6,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
            Some(Input {
                item: 409,
                damage: 0,
            }),
        ],
        output: Output {
            item: 168,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Special(Special::Repair),
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 332,
                damage: 0,
            }),
            Some(Input {
                item: 332,
                damage: 0,
            }),
            Some(Input {
                item: 332,
                damage: 0,
            }),
            Some(Input {
                item: 332,
                damage: 0,
            }),
        ],
        output: Output {
            item: 80,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 337,
                damage: 0,
            }),
            Some(Input {
                item: 337,
                damage: 0,
            }),
            Some(Input {
                item: 337,
                damage: 0,
            }),
            Some(Input {
                item: 337,
                damage: 0,
            }),
        ],
        output: Output {
            item: 82,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 336,
                damage: 0,
            }),
            Some(Input {
                item: 336,
                damage: 0,
            }),
            Some(Input {
                item: 336,
                damage: 0,
            }),
            Some(Input {
                item: 336,
                damage: 0,
            }),
        ],
        output: Output {
            item: 45,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 348,
                damage: 0,
            }),
            Some(Input {
                item: 348,
                damage: 0,
            }),
            Some(Input {
                item: 348,
                damage: 0,
            }),
            Some(Input {
                item: 348,
                damage: 0,
            }),
        ],
        output: Output {
            item: 89,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 406,
                damage: 0,
            }),
            Some(Input {
                item: 406,
                damage: 0,
            }),
            Some(Input {
                item: 406,
                damage: 0,
            }),
            Some(Input {
                item: 406,
                damage: 0,
            }),
        ],
        output: Output {
            item: 155,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 287,
                damage: 0,
            }),
            Some(Input {
                item: 287,
                damage: 0,
            }),
            Some(Input {
                item: 287,
                damage: 0,
            }),
            Some(Input {
                item: 287,
                damage: 0,
            }),
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 167,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 346,
                damage: 0,
            }),
            None,
            None,
            Some(Input {
                item: 391,
                damage: 0,
            }),
        ],
        output: Output {
            item: 398,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 2,
        inputs: &[
            Some(Input {
                item: 415,
                damage: 0,
            }),
            Some(Input {
                item: 415,
                damage: 0,
            }),
            Some(Input {
                item: 415,
                damage: 0,
            }),
            Some(Input {
                item: 415,
                damage: 0,
            }),
        ],
        output: Output {
            item: 334,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 3,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 269,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 3,
        inputs: &[
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 273,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 256,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 3,
        inputs: &[
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 277,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 3,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 284,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 3,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 268,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 3,
        inputs: &[
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 272,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 267,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 3,
        inputs: &[
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 264,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 276,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 3,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 283,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 3,
        inputs: &[
            Some(Input {
                item: 318,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 288,
                damage: 0,
            }),
        ],
        output: Output {
            item: 262,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 351,
                damage: 3,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
        ],
        output: Output {
            item: 357,
            count: 8,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input {
                item: 338,
                damage: 0,
            }),
            Some(Input {
                item: 338,
                damage: 0,
            }),
            Some(Input {
                item: 338,
                damage: 0,
            }),
        ],
        output: Output {
            item: 339,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input {
                item: 80,
                damage: 32767,
            }),
            Some(Input {
                item: 80,
                damage: 32767,
            }),
            Some(Input {
                item: 80,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 78,
            count: 6,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 44,
            count: 6,
            damage: 3,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input { item: 1, damage: 0 }),
            Some(Input { item: 1, damage: 0 }),
            Some(Input { item: 1, damage: 0 }),
        ],
        output: Output {
            item: 44,
            count: 6,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input {
                item: 24,
                damage: 32767,
            }),
            Some(Input {
                item: 24,
                damage: 32767,
            }),
            Some(Input {
                item: 24,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 44,
            count: 6,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input {
                item: 45,
                damage: 32767,
            }),
            Some(Input {
                item: 45,
                damage: 32767,
            }),
            Some(Input {
                item: 45,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 44,
            count: 6,
            damage: 4,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input {
                item: 98,
                damage: 32767,
            }),
            Some(Input {
                item: 98,
                damage: 32767,
            }),
            Some(Input {
                item: 98,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 44,
            count: 6,
            damage: 5,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input {
                item: 112,
                damage: 32767,
            }),
            Some(Input {
                item: 112,
                damage: 32767,
            }),
            Some(Input {
                item: 112,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 44,
            count: 6,
            damage: 6,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input {
                item: 155,
                damage: 32767,
            }),
            Some(Input {
                item: 155,
                damage: 32767,
            }),
            Some(Input {
                item: 155,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 44,
            count: 6,
            damage: 7,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input {
                item: 179,
                damage: 32767,
            }),
            Some(Input {
                item: 179,
                damage: 32767,
            }),
            Some(Input {
                item: 179,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 182,
            count: 6,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input { item: 5, damage: 0 }),
            Some(Input { item: 5, damage: 0 }),
            Some(Input { item: 5, damage: 0 }),
        ],
        output: Output {
            item: 126,
            count: 6,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input { item: 5, damage: 2 }),
            Some(Input { item: 5, damage: 2 }),
            Some(Input { item: 5, damage: 2 }),
        ],
        output: Output {
            item: 126,
            count: 6,
            damage: 2,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input { item: 5, damage: 1 }),
            Some(Input { item: 5, damage: 1 }),
            Some(Input { item: 5, damage: 1 }),
        ],
        output: Output {
            item: 126,
            count: 6,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input { item: 5, damage: 3 }),
            Some(Input { item: 5, damage: 3 }),
            Some(Input { item: 5, damage: 3 }),
        ],
        output: Output {
            item: 126,
            count: 6,
            damage: 3,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input { item: 5, damage: 4 }),
            Some(Input { item: 5, damage: 4 }),
            Some(Input { item: 5, damage: 4 }),
        ],
        output: Output {
            item: 126,
            count: 6,
            damage: 4,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input { item: 5, damage: 5 }),
            Some(Input { item: 5, damage: 5 }),
            Some(Input { item: 5, damage: 5 }),
        ],
        output: Output {
            item: 126,
            count: 6,
            damage: 5,
        },
    },
    Recipe::Shaped {
        width: 3,
        height: 1,
        inputs: &[
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
            Some(Input {
                item: 296,
                damage: 0,
            }),
        ],
        output: Output {
            item: 297,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 3,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 131,
            count: 2,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 54,
                damage: 32767,
            }),
            Some(Input {
                item: 131,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 146,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 44,
                damage: 1,
            }),
            Some(Input {
                item: 44,
                damage: 1,
            }),
        ],
        output: Output {
            item: 24,
            count: 1,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 182,
                damage: 0,
            }),
            Some(Input {
                item: 182,
                damage: 0,
            }),
        ],
        output: Output {
            item: 179,
            count: 1,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 44,
                damage: 7,
            }),
            Some(Input {
                item: 44,
                damage: 7,
            }),
        ],
        output: Output {
            item: 155,
            count: 1,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 155,
                damage: 0,
            }),
            Some(Input {
                item: 155,
                damage: 0,
            }),
        ],
        output: Output {
            item: 155,
            count: 2,
            damage: 2,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 44,
                damage: 5,
            }),
            Some(Input {
                item: 44,
                damage: 5,
            }),
        ],
        output: Output {
            item: 98,
            count: 1,
            damage: 3,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 0,
            }),
            Some(Input {
                item: 35,
                damage: 0,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 1,
            }),
            Some(Input {
                item: 35,
                damage: 1,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 2,
            }),
            Some(Input {
                item: 35,
                damage: 2,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 2,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 3,
            }),
            Some(Input {
                item: 35,
                damage: 3,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 3,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 4,
            }),
            Some(Input {
                item: 35,
                damage: 4,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 4,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 5,
            }),
            Some(Input {
                item: 35,
                damage: 5,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 5,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 6,
            }),
            Some(Input {
                item: 35,
                damage: 6,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 6,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 7,
            }),
            Some(Input {
                item: 35,
                damage: 7,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 7,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 8,
            }),
            Some(Input {
                item: 35,
                damage: 8,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 8,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 9,
            }),
            Some(Input {
                item: 35,
                damage: 9,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 9,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 10,
            }),
            Some(Input {
                item: 35,
                damage: 10,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 10,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 11,
            }),
            Some(Input {
                item: 35,
                damage: 11,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 11,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 12,
            }),
            Some(Input {
                item: 35,
                damage: 12,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 12,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 13,
            }),
            Some(Input {
                item: 35,
                damage: 13,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 13,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 14,
            }),
            Some(Input {
                item: 35,
                damage: 14,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 14,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 35,
                damage: 15,
            }),
            Some(Input {
                item: 35,
                damage: 15,
            }),
        ],
        output: Output {
            item: 171,
            count: 3,
            damage: 15,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 339,
                damage: 0,
            },
            Input {
                item: 339,
                damage: 0,
            },
            Input {
                item: 339,
                damage: 0,
            },
            Input {
                item: 334,
                damage: 0,
            },
        ],
        output: Output {
            item: 340,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 340,
                damage: 0,
            },
            Input {
                item: 351,
                damage: 0,
            },
            Input {
                item: 288,
                damage: 0,
            },
        ],
        output: Output {
            item: 386,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Special(Special::BannerPattern),
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 280,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 263,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 50,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 263,
                damage: 1,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 50,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 86,
                damage: 32767,
            }),
            Some(Input {
                item: 50,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 91,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 54,
                damage: 32767,
            }),
            Some(Input {
                item: 328,
                damage: 0,
            }),
        ],
        output: Output {
            item: 342,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 61,
                damage: 32767,
            }),
            Some(Input {
                item: 328,
                damage: 0,
            }),
        ],
        output: Output {
            item: 343,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 46,
                damage: 32767,
            }),
            Some(Input {
                item: 328,
                damage: 0,
            }),
        ],
        output: Output {
            item: 407,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 154,
                damage: 32767,
            }),
            Some(Input {
                item: 328,
                damage: 0,
            }),
        ],
        output: Output {
            item: 408,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 280,
                damage: 0,
            }),
            Some(Input {
                item: 4,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 69,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 331,
                damage: 0,
            }),
            Some(Input {
                item: 280,
                damage: 0,
            }),
        ],
        output: Output {
            item: 76,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input { item: 1, damage: 0 }),
            Some(Input { item: 1, damage: 0 }),
        ],
        output: Output {
            item: 70,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 5,
                damage: 32767,
            }),
            Some(Input {
                item: 5,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 72,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 265,
                damage: 0,
            }),
            Some(Input {
                item: 265,
                damage: 0,
            }),
        ],
        output: Output {
            item: 148,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 2,
        height: 1,
        inputs: &[
            Some(Input {
                item: 266,
                damage: 0,
            }),
            Some(Input {
                item: 266,
                damage: 0,
            }),
        ],
        output: Output {
            item: 147,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 2,
        inputs: &[
            Some(Input {
                item: 341,
                damage: 0,
            }),
            Some(Input {
                item: 33,
                damage: 32767,
            }),
        ],
        output: Output {
            item: 29,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 41,
            damage: 32767,
        })],
        output: Output {
            item: 266,
            count: 9,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 42,
            damage: 32767,
        })],
        output: Output {
            item: 265,
            count: 9,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 57,
            damage: 32767,
        })],
        output: Output {
            item: 264,
            count: 9,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 133,
            damage: 32767,
        })],
        output: Output {
            item: 388,
            count: 9,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 22,
            damage: 32767,
        })],
        output: Output {
            item: 351,
            count: 9,
            damage: 4,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 152,
            damage: 32767,
        })],
        output: Output {
            item: 331,
            count: 9,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 173,
            damage: 32767,
        })],
        output: Output {
            item: 263,
            count: 9,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 170,
            damage: 32767,
        })],
        output: Output {
            item: 296,
            count: 9,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 165,
            damage: 32767,
        })],
        output: Output {
            item: 341,
            count: 9,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 266,
            damage: 0,
        })],
        output: Output {
            item: 371,
            count: 9,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 360,
            damage: 0,
        })],
        output: Output {
            item: 362,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 86,
            damage: 32767,
        })],
        output: Output {
            item: 361,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 338,
            damage: 0,
        })],
        output: Output {
            item: 353,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 17,
            damage: 0,
        })],
        output: Output {
            item: 5,
            count: 4,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 17,
            damage: 1,
        })],
        output: Output {
            item: 5,
            count: 4,
            damage: 1,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 17,
            damage: 2,
        })],
        output: Output {
            item: 5,
            count: 4,
            damage: 2,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 17,
            damage: 3,
        })],
        output: Output {
            item: 5,
            count: 4,
            damage: 3,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 162,
            damage: 0,
        })],
        output: Output {
            item: 5,
            count: 4,
            damage: 4,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 162,
            damage: 1,
        })],
        output: Output {
            item: 5,
            count: 4,
            damage: 5,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input { item: 1, damage: 0 })],
        output: Output {
            item: 77,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shaped {
        width: 1,
        height: 1,
        inputs: &[Some(Input {
            item: 5,
            damage: 32767,
        })],
        output: Output {
            item: 143,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 4,
            },
            Input {
                item: 351,
                damage: 1,
            },
            Input {
                item: 351,
                damage: 1,
            },
            Input {
                item: 351,
                damage: 15,
            },
        ],
        output: Output {
            item: 351,
            count: 4,
            damage: 13,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 39,
                damage: 0,
            },
            Input {
                item: 40,
                damage: 0,
            },
            Input {
                item: 281,
                damage: 0,
            },
        ],
        output: Output {
            item: 282,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 86,
                damage: 0,
            },
            Input {
                item: 353,
                damage: 0,
            },
            Input {
                item: 344,
                damage: 0,
            },
        ],
        output: Output {
            item: 400,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 375,
                damage: 0,
            },
            Input {
                item: 39,
                damage: 0,
            },
            Input {
                item: 353,
                damage: 0,
            },
        ],
        output: Output {
            item: 376,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 0,
            },
            Input {
                item: 351,
                damage: 15,
            },
            Input {
                item: 351,
                damage: 15,
            },
        ],
        output: Output {
            item: 351,
            count: 3,
            damage: 7,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 4,
            },
            Input {
                item: 351,
                damage: 1,
            },
            Input {
                item: 351,
                damage: 9,
            },
        ],
        output: Output {
            item: 351,
            count: 3,
            damage: 13,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 289,
                damage: 0,
            },
            Input {
                item: 377,
                damage: 0,
            },
            Input {
                item: 263,
                damage: 0,
            },
        ],
        output: Output {
            item: 385,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 289,
                damage: 0,
            },
            Input {
                item: 377,
                damage: 0,
            },
            Input {
                item: 263,
                damage: 1,
            },
        ],
        output: Output {
            item: 385,
            count: 3,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 377,
                damage: 0,
            },
            Input {
                item: 341,
                damage: 0,
            },
        ],
        output: Output {
            item: 378,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 98,
                damage: 0,
            },
            Input {
                item: 106,
                damage: 0,
            },
        ],
        output: Output {
            item: 98,
            count: 1,
            damage: 1,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input { item: 4, damage: 0 },
            Input {
                item: 106,
                damage: 0,
            },
        ],
        output: Output {
            item: 48,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input { item: 1, damage: 3 },
            Input {
                item: 406,
                damage: 0,
            },
        ],
        output: Output {
            item: 1,
            count: 1,
            damage: 1,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input { item: 1, damage: 3 }, Input { item: 4, damage: 0 }],
        output: Output {
            item: 1,
            count: 2,
            damage: 5,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 15,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 14,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 1,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 13,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 2,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 12,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 3,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 11,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 4,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 10,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 5,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 9,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 6,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 8,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 7,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 7,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 8,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 6,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 9,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 5,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 10,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 4,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 11,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 3,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 12,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 2,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 13,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 1,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 14,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 0,
            },
            Input {
                item: 35,
                damage: 0,
            },
        ],
        output: Output {
            item: 35,
            count: 1,
            damage: 15,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 1,
            },
            Input {
                item: 351,
                damage: 15,
            },
        ],
        output: Output {
            item: 351,
            count: 2,
            damage: 9,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 1,
            },
            Input {
                item: 351,
                damage: 11,
            },
        ],
        output: Output {
            item: 351,
            count: 2,
            damage: 14,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 2,
            },
            Input {
                item: 351,
                damage: 15,
            },
        ],
        output: Output {
            item: 351,
            count: 2,
            damage: 10,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 0,
            },
            Input {
                item: 351,
                damage: 15,
            },
        ],
        output: Output {
            item: 351,
            count: 2,
            damage: 8,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 8,
            },
            Input {
                item: 351,
                damage: 15,
            },
        ],
        output: Output {
            item: 351,
            count: 2,
            damage: 7,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 4,
            },
            Input {
                item: 351,
                damage: 15,
            },
        ],
        output: Output {
            item: 351,
            count: 2,
            damage: 12,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 4,
            },
            Input {
                item: 351,
                damage: 2,
            },
        ],
        output: Output {
            item: 351,
            count: 2,
            damage: 6,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 4,
            },
            Input {
                item: 351,
                damage: 1,
            },
        ],
        output: Output {
            item: 351,
            count: 2,
            damage: 5,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 351,
                damage: 5,
            },
            Input {
                item: 351,
                damage: 9,
            },
        ],
        output: Output {
            item: 351,
            count: 2,
            damage: 13,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 265,
                damage: 0,
            },
            Input {
                item: 318,
                damage: 0,
            },
        ],
        output: Output {
            item: 259,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[
            Input {
                item: 368,
                damage: 0,
            },
            Input {
                item: 377,
                damage: 0,
            },
        ],
        output: Output {
            item: 381,
            count: 1,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 369,
            damage: 0,
        }],
        output: Output {
            item: 377,
            count: 2,
            damage: 0,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 37,
            damage: 0,
        }],
        output: Output {
            item: 351,
            count: 1,
            damage: 11,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 38,
            damage: 0,
        }],
        output: Output {
            item: 351,
            count: 1,
            damage: 1,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 352,
            damage: 0,
        }],
        output: Output {
            item: 351,
            count: 3,
            damage: 15,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 38,
            damage: 1,
        }],
        output: Output {
            item: 351,
            count: 1,
            damage: 12,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 38,
            damage: 2,
        }],
        output: Output {
            item: 351,
            count: 1,
            damage: 13,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 38,
            damage: 3,
        }],
        output: Output {
            item: 351,
            count: 1,
            damage: 7,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 38,
            damage: 4,
        }],
        output: Output {
            item: 351,
            count: 1,
            damage: 1,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 38,
            damage: 5,
        }],
        output: Output {
            item: 351,
            count: 1,
            damage: 14,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 38,
            damage: 6,
        }],
        output: Output {
            item: 351,
            count: 1,
            damage: 7,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 38,
            damage: 7,
        }],
        output: Output {
            item: 351,
            count: 1,
            damage: 9,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 38,
            damage: 8,
        }],
        output: Output {
            item: 351,
            count: 1,
            damage: 7,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 175,
            damage: 0,
        }],
        output: Output {
            item: 351,
            count: 2,
            damage: 11,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 175,
            damage: 1,
        }],
        output: Output {
            item: 351,
            count: 2,
            damage: 13,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 175,
            damage: 4,
        }],
        output: Output {
            item: 351,
            count: 2,
            damage: 1,
        },
    },
    Recipe::Shapeless {
        inputs: &[Input {
            item: 175,
            damage: 5,
        }],
        output: Output {
            item: 351,
            count: 2,
            damage: 9,
        },
    },
];
