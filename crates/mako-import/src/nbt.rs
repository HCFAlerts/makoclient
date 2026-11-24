const MAX_DEPTH: usize = 16;
const MAX_LIST: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Tag {
    Byte(i8),
    String(String),
    List(Vec<Tag>),
    Compound(Vec<(String, Tag)>),
    Other,
}

impl Tag {
    pub fn get(&self, name: &str) -> Option<&Tag> {
        match self {
            Self::Compound(entries) => entries
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, tag)| tag),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_byte(&self) -> Option<i8> {
        match self {
            Self::Byte(value) => Some(*value),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum NbtError {
    #[error("the NBT data ends early")]
    Truncated,
    #[error("the NBT data is not valid")]
    Invalid,
    #[error("the NBT data is nested too deeply")]
    TooDeep,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], NbtError> {
        let end = self.at.checked_add(count).ok_or(NbtError::Truncated)?;
        let slice = self.bytes.get(self.at..end).ok_or(NbtError::Truncated)?;
        self.at = end;
        Ok(slice)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], NbtError> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, NbtError> {
        Ok(self.array::<1>()?[0])
    }

    fn length(&mut self) -> Result<usize, NbtError> {
        let value = i32::from_be_bytes(self.array()?);
        usize::try_from(value).map_err(|_| NbtError::Invalid)
    }

    fn string(&mut self) -> Result<String, NbtError> {
        let length = u16::from_be_bytes(self.array()?) as usize;
        Ok(String::from_utf8_lossy(self.take(length)?).into_owned())
    }

    fn payload(&mut self, kind: u8, depth: usize) -> Result<Tag, NbtError> {
        if depth > MAX_DEPTH {
            return Err(NbtError::TooDeep);
        }
        Ok(match kind {
            1 => Tag::Byte(self.u8()? as i8),
            2 => {
                self.take(2)?;
                Tag::Other
            }
            3 | 5 => {
                self.take(4)?;
                Tag::Other
            }
            4 | 6 => {
                self.take(8)?;
                Tag::Other
            }
            7 => {
                let count = self.length()?;
                self.take(count)?;
                Tag::Other
            }
            8 => Tag::String(self.string()?),
            9 => {
                let item = self.u8()?;
                let count = self.length()?;
                if count > MAX_LIST || (item == 0 && count > 0) {
                    return Err(NbtError::Invalid);
                }
                let mut items = Vec::with_capacity(count.min(64));
                for _ in 0..count {
                    items.push(self.payload(item, depth + 1)?);
                }
                Tag::List(items)
            }
            10 => {
                let mut entries = Vec::new();
                loop {
                    let child = self.u8()?;
                    if child == 0 {
                        break;
                    }
                    if entries.len() >= MAX_LIST {
                        return Err(NbtError::Invalid);
                    }
                    let name = self.string()?;
                    entries.push((name, self.payload(child, depth + 1)?));
                }
                Tag::Compound(entries)
            }
            11 | 12 => {
                let count = self.length()?;
                let width = if kind == 11 { 4 } else { 8 };
                self.take(count.checked_mul(width).ok_or(NbtError::Invalid)?)?;
                Tag::Other
            }
            _ => return Err(NbtError::Invalid),
        })
    }
}

pub(crate) fn read_root(bytes: &[u8]) -> Result<Tag, NbtError> {
    let mut reader = Reader { bytes, at: 0 };
    if reader.u8()? != 10 {
        return Err(NbtError::Invalid);
    }
    reader.string()?;
    reader.payload(10, 0)
}

#[cfg(test)]
pub(crate) mod write {
    pub type Field<'a> = (&'a str, Option<&'a str>, Option<i8>);

    pub fn name(out: &mut Vec<u8>, kind: u8, name: &str) {
        out.push(kind);
        string(out, name);
    }

    pub fn string(out: &mut Vec<u8>, text: &str) {
        out.extend_from_slice(&(text.len() as u16).to_be_bytes());
        out.extend_from_slice(text.as_bytes());
    }

    pub fn string_tag(out: &mut Vec<u8>, key: &str, value: &str) {
        name(out, 8, key);
        string(out, value);
    }

    pub fn byte_tag(out: &mut Vec<u8>, key: &str, value: i8) {
        name(out, 1, key);
        out.push(value as u8);
    }

    pub fn servers(entries: &[&[Field]]) -> Vec<u8> {
        let mut out = Vec::new();
        name(&mut out, 10, "");
        name(&mut out, 9, "servers");
        out.push(10);
        out.extend_from_slice(&(entries.len() as i32).to_be_bytes());
        for entry in entries {
            for (key, text, byte) in *entry {
                if let Some(text) = text {
                    string_tag(&mut out, key, text);
                }
                if let Some(byte) = byte {
                    byte_tag(&mut out, key, *byte);
                }
            }
            out.push(0);
        }
        out.push(0);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_tag_kind_and_keeps_strings_and_bytes() {
        let mut data = Vec::new();
        write::name(&mut data, 10, "root");
        write::byte_tag(&mut data, "b", -3);
        write::name(&mut data, 2, "s");
        data.extend_from_slice(&7i16.to_be_bytes());
        write::name(&mut data, 3, "i");
        data.extend_from_slice(&1i32.to_be_bytes());
        write::name(&mut data, 4, "l");
        data.extend_from_slice(&1i64.to_be_bytes());
        write::name(&mut data, 5, "f");
        data.extend_from_slice(&1f32.to_be_bytes());
        write::name(&mut data, 6, "d");
        data.extend_from_slice(&1f64.to_be_bytes());
        write::name(&mut data, 7, "ba");
        data.extend_from_slice(&2i32.to_be_bytes());
        data.extend_from_slice(&[1, 2]);
        write::name(&mut data, 11, "ia");
        data.extend_from_slice(&1i32.to_be_bytes());
        data.extend_from_slice(&5i32.to_be_bytes());
        write::name(&mut data, 12, "la");
        data.extend_from_slice(&0i32.to_be_bytes());
        write::name(&mut data, 9, "empty");
        data.push(0);
        data.extend_from_slice(&0i32.to_be_bytes());
        write::string_tag(&mut data, "text", "héllo");
        data.push(0);
        let root = read_root(&data).unwrap();
        assert_eq!(root.get("b").and_then(Tag::as_byte), Some(-3));
        assert_eq!(root.get("text").and_then(Tag::as_str), Some("héllo"));
        assert_eq!(root.get("empty"), Some(&Tag::List(Vec::new())));
        assert_eq!(root.get("i"), Some(&Tag::Other));
    }

    #[test]
    fn truncated_bad_and_deep_data_are_errors_not_panics() {
        let full = write::servers(&[&[("name", Some("A"), None)]]);
        for end in 0..full.len() {
            assert!(read_root(&full[..end]).is_err(), "{end}");
        }
        assert_eq!(read_root(&[8, 0, 0]), Err(NbtError::Invalid));
        let mut negative = Vec::new();
        write::name(&mut negative, 10, "");
        write::name(&mut negative, 7, "x");
        negative.extend_from_slice(&(-1i32).to_be_bytes());
        assert_eq!(read_root(&negative), Err(NbtError::Invalid));
        let mut huge = Vec::new();
        write::name(&mut huge, 10, "");
        write::name(&mut huge, 9, "x");
        huge.push(1);
        huge.extend_from_slice(&i32::MAX.to_be_bytes());
        assert_eq!(read_root(&huge), Err(NbtError::Invalid));
        let mut deep = Vec::new();
        write::name(&mut deep, 10, "");
        for _ in 0..40 {
            write::name(&mut deep, 10, "c");
        }
        assert_eq!(read_root(&deep), Err(NbtError::TooDeep));
    }
}
