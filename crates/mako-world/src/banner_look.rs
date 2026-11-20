pub const MAX_BANNER_LAYERS: usize = 16;
const ITEM_BANNER: u16 = 425;
const MAX_DEPTH: u32 = 16;
const MAX_ENTRIES: u32 = 4096;
const TAG_END: u8 = 0;
const TAG_BYTE: u8 = 1;
const TAG_SHORT: u8 = 2;
const TAG_INT: u8 = 3;
const TAG_LONG: u8 = 4;
const TAG_FLOAT: u8 = 5;
const TAG_DOUBLE: u8 = 6;
const TAG_BYTE_ARRAY: u8 = 7;
const TAG_STRING: u8 = 8;
const TAG_LIST: u8 = 9;
const TAG_COMPOUND: u8 = 10;
const TAG_INT_ARRAY: u8 = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BannerLook {
    pub base: u8,
    pub count: u8,
    pub layers: [[u8; 4]; MAX_BANNER_LAYERS],
}

impl BannerLook {
    pub fn from_item(item: u16, damage: i16, raw_tag: Option<&[u8]>) -> Option<Self> {
        if item != ITEM_BANNER {
            return None;
        }
        let mut reader = Reader {
            data: raw_tag?,
            at: 0,
            budget: MAX_ENTRIES,
        };
        let mut look = Self {
            base: (damage & 15) as u8,
            count: 0,
            layers: [[0; 4]; MAX_BANNER_LAYERS],
        };
        if reader.byte()? != TAG_COMPOUND {
            return None;
        }
        reader.skip_text()?;
        reader.root(&mut look)?;
        (look.count > 0).then_some(look)
    }

    pub fn layer_code(&self, index: usize) -> Option<&str> {
        if index >= usize::from(self.count) {
            return None;
        }
        let layer = self.layers.get(index)?;
        let len = layer[..3].iter().position(|b| *b == 0).unwrap_or(3);
        std::str::from_utf8(&layer[..len]).ok()
    }

    pub fn layer_color(&self, index: usize) -> u8 {
        self.layers.get(index).map_or(0, |layer| layer[3])
    }
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
    budget: u32,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let end = self.at.checked_add(n)?;
        let out = self.data.get(self.at..end)?;
        self.at = end;
        Some(out)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    fn short(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }

    fn int(&mut self) -> Option<i32> {
        self.take(4)
            .map(|b| i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn text(&mut self) -> Option<&[u8]> {
        let len = usize::from(self.short()?);
        self.take(len)
    }

    fn skip_text(&mut self) -> Option<()> {
        self.text().map(|_| ())
    }

    fn skip(&mut self, tag: u8, depth: u32) -> Option<()> {
        self.budget = self.budget.checked_sub(1)?;
        if depth > MAX_DEPTH {
            return None;
        }
        match tag {
            TAG_BYTE => self.take(1).map(|_| ()),
            TAG_SHORT => self.take(2).map(|_| ()),
            TAG_INT | TAG_FLOAT => self.take(4).map(|_| ()),
            TAG_LONG | TAG_DOUBLE => self.take(8).map(|_| ()),
            TAG_BYTE_ARRAY => {
                let len = usize::try_from(self.int()?).ok()?;
                self.take(len).map(|_| ())
            }
            TAG_INT_ARRAY => {
                let len = usize::try_from(self.int()?).ok()?;
                self.take(len.checked_mul(4)?).map(|_| ())
            }
            TAG_STRING => self.skip_text(),
            TAG_LIST => {
                let inner = self.byte()?;
                let len = self.int()?;
                for _ in 0..len.max(0) {
                    self.skip(inner, depth + 1)?;
                }
                Some(())
            }
            TAG_COMPOUND => loop {
                let tag = self.byte()?;
                if tag == TAG_END {
                    return Some(());
                }
                self.skip_text()?;
                self.skip(tag, depth + 1)?;
            },
            _ => None,
        }
    }

    fn root(&mut self, look: &mut BannerLook) -> Option<()> {
        loop {
            let tag = self.byte()?;
            if tag == TAG_END {
                return Some(());
            }
            let name = self.text()?;
            if tag == TAG_COMPOUND && name == b"BlockEntityTag" {
                self.entity_tag(look)?;
            } else {
                self.skip(tag, 1)?;
            }
        }
    }

    fn entity_tag(&mut self, look: &mut BannerLook) -> Option<()> {
        loop {
            let tag = self.byte()?;
            if tag == TAG_END {
                return Some(());
            }
            let name = self.text()?;
            match (tag, name) {
                (TAG_INT, b"Base") => look.base = (self.int()? & 15) as u8,
                (TAG_LIST, b"Patterns") => self.patterns(look)?,
                _ => self.skip(tag, 2)?,
            }
        }
    }

    fn patterns(&mut self, look: &mut BannerLook) -> Option<()> {
        let inner = self.byte()?;
        let len = self.int()?;
        for _ in 0..len.max(0) {
            if inner != TAG_COMPOUND {
                self.skip(inner, 3)?;
                continue;
            }
            let mut code = [0u8; 3];
            let mut known = false;
            let mut color = 0u8;
            loop {
                let tag = self.byte()?;
                if tag == TAG_END {
                    break;
                }
                let name = self.text()?;
                match (tag, name) {
                    (TAG_STRING, b"Pattern") => {
                        let text = self.text()?;
                        if (1..=3).contains(&text.len()) {
                            code = [0; 3];
                            code[..text.len()].copy_from_slice(text);
                            known = true;
                        }
                    }
                    (TAG_INT, b"Color") => color = (self.int()? & 15) as u8,
                    _ => self.skip(tag, 4)?,
                }
            }
            if known && usize::from(look.count) < MAX_BANNER_LAYERS {
                look.layers[usize::from(look.count)] = [code[0], code[1], code[2], color];
                look.count += 1;
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(tag: u8, name: &str, payload: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        out.extend((name.len() as u16).to_be_bytes());
        out.extend(name.as_bytes());
        out.extend(payload);
        out
    }

    fn pattern(code: &str, color: i32) -> Vec<u8> {
        let mut text = (code.len() as u16).to_be_bytes().to_vec();
        text.extend(code.as_bytes());
        let mut body = named(TAG_STRING, "Pattern", &text);
        body.extend(named(TAG_INT, "Color", &color.to_be_bytes()));
        body.push(TAG_END);
        body
    }

    fn banner_tag(patterns: &[(&str, i32)], base: Option<i32>) -> Vec<u8> {
        let mut list = vec![TAG_COMPOUND];
        list.extend((patterns.len() as i32).to_be_bytes());
        for (code, color) in patterns {
            list.extend(pattern(code, *color));
        }
        let mut inner = Vec::new();
        if let Some(base) = base {
            inner.extend(named(TAG_INT, "Base", &base.to_be_bytes()));
        }
        inner.extend(named(TAG_LIST, "Patterns", &list));
        inner.push(TAG_END);
        let mut root = named(TAG_COMPOUND, "", &[]);
        root.extend(named(TAG_COMPOUND, "BlockEntityTag", &inner));
        root.push(TAG_END);
        root
    }

    #[test]
    fn reads_patterns_colours_and_base() {
        let raw = banner_tag(&[("bs", 1), ("cbo", 7)], Some(9));
        let look = BannerLook::from_item(425, 4, Some(&raw)).expect("look");
        assert_eq!(look.base, 9);
        assert_eq!(look.count, 2);
        assert_eq!(look.layer_code(0), Some("bs"));
        assert_eq!(look.layer_code(1), Some("cbo"));
        assert_eq!(look.layer_code(2), None);
        assert_eq!(look.layer_color(1), 7);
    }

    #[test]
    fn the_base_falls_back_to_the_damage_value() {
        let raw = banner_tag(&[("bs", 1)], None);
        let look = BannerLook::from_item(425, 4, Some(&raw)).expect("look");
        assert_eq!(look.base, 4);
    }

    #[test]
    fn other_items_and_plain_banners_have_no_look() {
        let raw = banner_tag(&[("bs", 1)], None);
        assert!(BannerLook::from_item(276, 0, Some(&raw)).is_none());
        assert!(BannerLook::from_item(425, 0, None).is_none());
        let empty = banner_tag(&[], None);
        assert!(BannerLook::from_item(425, 0, Some(&empty)).is_none());
    }

    #[test]
    fn broken_data_is_refused() {
        let raw = banner_tag(&[("bs", 1)], None);
        for cut in 0..raw.len() - 1 {
            assert!(BannerLook::from_item(425, 0, Some(&raw[..cut])).is_none());
        }
        assert!(BannerLook::from_item(425, 0, Some(&[TAG_LIST, 0, 0])).is_none());
    }

    #[test]
    fn extra_layers_are_dropped() {
        let many: Vec<(&str, i32)> = (0..20).map(|_| ("bs", 2)).collect();
        let raw = banner_tag(&many, None);
        let look = BannerLook::from_item(425, 0, Some(&raw)).expect("look");
        assert_eq!(usize::from(look.count), MAX_BANNER_LAYERS);
    }
}
