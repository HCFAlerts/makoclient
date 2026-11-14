#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub item: u16,
    pub damage: i16,
    pub tag: &'static [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tab {
    pub id: &'static str,
    pub key: &'static str,
    pub icon: (u16, i16),
    pub column: u8,
    pub top: bool,
    pub scrollbar: bool,
    pub tooltip: bool,
    pub texture: &'static str,
    pub items: &'static [Entry],
}
