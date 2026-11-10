use std::io::{self, Read};

use mako_world::{Enchantment, ItemStack};

use crate::codec::{
    read_i8, read_i16, read_i32, read_u8, read_u16, write_i8, write_i16, write_i32, write_u8,
    write_u16,
};
use crate::error::{Error, Result};

pub const MAX_NBT_DEPTH: usize = 512;
pub const MAX_ENCHANTMENTS: usize = 64;
const ENCHANTMENT_LIST: &[u8] = b"ench";
const ENCHANTMENT_ID: &[u8] = b"id";
const ENCHANTMENT_LEVEL: &[u8] = b"lvl";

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

fn skip<R: Read>(r: &mut R, len: u64) -> Result<()> {
    let copied = io::copy(&mut r.take(len), &mut io::sink())?;
    if copied != len {
        return Err(Error::UnexpectedEof);
    }
    Ok(())
}

fn skip_string<R: Read>(r: &mut R) -> Result<()> {
    let len = u64::from(read_u16(r)?);
    skip(r, len)
}

fn read_len<R: Read>(r: &mut R) -> Result<u64> {
    let len = read_i32(r)?;
    u64::try_from(len).map_err(|_| Error::NegativeLength(i64::from(len)))
}

fn read_name<R: Read>(r: &mut R, keep: &[&[u8]]) -> Result<Option<usize>> {
    let len = u64::from(read_u16(r)?);
    let longest = keep.iter().map(|k| k.len()).max().unwrap_or(0) as u64;
    if len > longest {
        skip(r, len)?;
        return Ok(None);
    }
    let mut buf = [0u8; 8];
    let slice = &mut buf[..len as usize];
    r.read_exact(slice)?;
    Ok(keep.iter().position(|k| *k == &*slice))
}

fn skip_payload<R: Read>(r: &mut R, tag: u8, depth: usize) -> Result<()> {
    if depth > MAX_NBT_DEPTH {
        return Err(Error::NbtTooDeep);
    }
    match tag {
        TAG_BYTE => skip(r, 1),
        TAG_SHORT => skip(r, 2),
        TAG_INT | TAG_FLOAT => skip(r, 4),
        TAG_LONG | TAG_DOUBLE => skip(r, 8),
        TAG_BYTE_ARRAY => {
            let len = read_len(r)?;
            skip(r, len)
        }
        TAG_STRING => skip_string(r),
        TAG_INT_ARRAY => {
            let len = read_len(r)?;
            skip(r, len * 4)
        }
        TAG_LIST => {
            let element = read_u8(r)?;
            let len = read_len(r)?;
            match element {
                TAG_END if len == 0 => Ok(()),
                TAG_END => Err(Error::InvalidNbt("list of end tags")),
                TAG_BYTE => skip(r, len),
                TAG_SHORT => skip(r, len * 2),
                TAG_INT | TAG_FLOAT => skip(r, len * 4),
                TAG_LONG | TAG_DOUBLE => skip(r, len * 8),
                _ => {
                    for _ in 0..len {
                        skip_payload(r, element, depth + 1)?;
                    }
                    Ok(())
                }
            }
        }
        TAG_COMPOUND => loop {
            let child = read_u8(r)?;
            if child == TAG_END {
                return Ok(());
            }
            skip_string(r)?;
            skip_payload(r, child, depth + 1)?;
        },
        _ => Err(Error::InvalidNbt("unknown tag type")),
    }
}

fn read_enchantment<R: Read>(r: &mut R) -> Result<Enchantment> {
    let mut found = Enchantment { id: 0, level: 0 };
    loop {
        let tag = read_u8(r)?;
        if tag == TAG_END {
            return Ok(found);
        }
        let name = read_name(r, &[ENCHANTMENT_ID, ENCHANTMENT_LEVEL])?;
        match (name, tag) {
            (Some(0), TAG_SHORT) => found.id = read_i16(r)?,
            (Some(1), TAG_SHORT) => found.level = read_i16(r)?,
            _ => skip_payload(r, tag, 3)?,
        }
    }
}

fn read_enchantments<R: Read>(r: &mut R, out: &mut Vec<Enchantment>) -> Result<()> {
    let element = read_u8(r)?;
    let len = read_len(r)?;
    if element == TAG_END && len > 0 {
        return Err(Error::InvalidNbt("list of end tags"));
    }
    if element != TAG_COMPOUND {
        for _ in 0..len {
            skip_payload(r, element, 2)?;
        }
        return Ok(());
    }
    for _ in 0..len {
        let enchantment = read_enchantment(r)?;
        if out.len() < MAX_ENCHANTMENTS {
            out.push(enchantment);
        }
    }
    Ok(())
}

fn read_item_tag<R: Read>(r: &mut R, out: &mut Vec<Enchantment>) -> Result<()> {
    let root = read_u8(r)?;
    if root == TAG_END {
        return Ok(());
    }
    skip_string(r)?;
    if root != TAG_COMPOUND {
        return skip_payload(r, root, 1);
    }
    loop {
        let tag = read_u8(r)?;
        if tag == TAG_END {
            return Ok(());
        }
        let name = read_name(r, &[ENCHANTMENT_LIST])?;
        if name == Some(0) && tag == TAG_LIST {
            read_enchantments(r, out)?;
        } else {
            skip_payload(r, tag, 2)?;
        }
    }
}

pub fn read_slot<R: Read>(r: &mut R) -> Result<Option<ItemStack>> {
    let item = read_i16(r)?;
    if item < 0 {
        return Ok(None);
    }
    let count = read_i8(r)?;
    let damage = read_i16(r)?;
    let mut enchantments = Vec::new();
    read_item_tag(r, &mut enchantments)?;
    Ok(Some(ItemStack {
        item: item as u16,
        count: count as u8,
        damage,
        enchantments,
    }))
}

fn write_name(out: &mut Vec<u8>, name: &[u8]) {
    write_u16(out, name.len() as u16);
    out.extend_from_slice(name);
}

pub fn write_slot(out: &mut Vec<u8>, stack: Option<&ItemStack>) {
    let Some(stack) = stack else {
        write_i16(out, -1);
        return;
    };
    write_i16(out, stack.item as i16);
    write_i8(out, stack.count as i8);
    write_i16(out, stack.damage);
    if stack.enchantments.is_empty() {
        write_u8(out, TAG_END);
        return;
    }
    write_u8(out, TAG_COMPOUND);
    write_name(out, b"");
    write_u8(out, TAG_LIST);
    write_name(out, ENCHANTMENT_LIST);
    write_u8(out, TAG_COMPOUND);
    write_i32(out, stack.enchantments.len() as i32);
    for e in &stack.enchantments {
        write_u8(out, TAG_SHORT);
        write_name(out, ENCHANTMENT_ID);
        write_i16(out, e.id);
        write_u8(out, TAG_SHORT);
        write_name(out, ENCHANTMENT_LEVEL);
        write_i16(out, e.level);
        write_u8(out, TAG_END);
    }
    write_u8(out, TAG_END);
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: [u8; 5] = [0x01, 0x16, 1, 0, 0];

    fn stack(ench: &[(i16, i16)]) -> ItemStack {
        ItemStack {
            item: 278,
            count: 1,
            damage: 3,
            enchantments: ench
                .iter()
                .map(|&(id, level)| Enchantment { id, level })
                .collect(),
        }
    }

    fn round_trip(item: Option<ItemStack>) {
        let mut bytes = Vec::new();
        write_slot(&mut bytes, item.as_ref());
        let mut r = bytes.as_slice();
        assert_eq!(read_slot(&mut r).unwrap(), item);
        assert!(r.is_empty());
    }

    fn with_root(tags: &[u8]) -> Vec<u8> {
        let mut bytes = HEADER.to_vec();
        bytes.extend([TAG_COMPOUND, 0, 0]);
        bytes.extend(tags);
        bytes
    }

    #[test]
    fn slots_round_trip() {
        round_trip(None);
        round_trip(Some(stack(&[])));
        round_trip(Some(stack(&[(32, 5), (34, 3)])));
    }

    #[test]
    fn unrelated_tags_are_skipped() {
        let mut tags = vec![TAG_COMPOUND, 0, 7];
        tags.extend(b"display");
        tags.extend([TAG_LIST, 0, 4]);
        tags.extend(b"Lore");
        tags.extend([TAG_STRING, 0, 0, 0, 1, 0, 2, b'h', b'i', TAG_END]);
        tags.extend([TAG_LIST, 0, 4]);
        tags.extend(b"ench");
        tags.extend([TAG_COMPOUND, 0, 0, 0, 1]);
        tags.extend([TAG_BYTE, 0, 1, b'x', 9]);
        tags.extend([TAG_SHORT, 0, 2, b'i', b'd', 0, 35]);
        tags.extend([TAG_SHORT, 0, 3, b'l', b'v', b'l', 0, 2]);
        tags.extend([TAG_END, TAG_END]);
        let item = read_slot(&mut with_root(&tags).as_slice())
            .unwrap()
            .unwrap();
        assert_eq!(item.item, 278);
        assert_eq!(item.enchantments, [Enchantment { id: 35, level: 2 }]);
    }

    #[test]
    fn hostile_nbt_is_rejected() {
        let mut deep = with_root(&[]);
        for _ in 0..600 {
            deep.extend([TAG_COMPOUND, 0, 1, b'a']);
        }
        assert!(matches!(
            read_slot(&mut deep.as_slice()),
            Err(Error::NbtTooDeep)
        ));
        let huge = with_root(&[TAG_BYTE_ARRAY, 0, 1, b'a', 0x7f, 0xff, 0xff, 0xff]);
        assert!(read_slot(&mut huge.as_slice()).is_err());
        let negative = with_root(&[TAG_BYTE_ARRAY, 0, 1, b'a', 0xff, 0xff, 0xff, 0xff]);
        assert!(read_slot(&mut negative.as_slice()).is_err());
        let end_list = with_root(&[TAG_LIST, 0, 1, b'a', TAG_END, 0x7f, 0xff, 0xff, 0xff]);
        assert!(read_slot(&mut end_list.as_slice()).is_err());
        let ench_end_list = with_root(&[
            TAG_LIST, 0, 4, b'e', b'n', b'c', b'h', TAG_END, 0x7f, 0xff, 0xff, 0xff,
        ]);
        assert!(read_slot(&mut ench_end_list.as_slice()).is_err());
        assert!(read_slot(&mut with_root(&[]).as_slice()).is_err());
    }

    #[test]
    fn enchantment_count_is_capped() {
        let many: Vec<(i16, i16)> = (0..100).map(|i| (i, 1)).collect();
        let mut bytes = Vec::new();
        write_slot(&mut bytes, Some(&stack(&many)));
        let item = read_slot(&mut bytes.as_slice()).unwrap().unwrap();
        assert_eq!(item.enchantments.len(), MAX_ENCHANTMENTS);
    }
}
