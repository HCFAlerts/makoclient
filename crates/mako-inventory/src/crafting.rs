pub const ANY_DAMAGE: i16 = 32767;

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
