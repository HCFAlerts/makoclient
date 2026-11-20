use std::fs::File;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::path::Path;

pub(crate) const MAX_ICON_SIDE: u32 = 256;
pub(crate) const MAX_ICON_BYTES: usize = 1 << 20;
const MAX_RESOURCE_BYTES: u64 = 32 << 20;
const MAX_ENTRIES: usize = 512;
const RT_ICON: u32 = 3;
const RT_GROUP_ICON: u32 = 14;
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn u16_at(bytes: &[u8], offset: usize) -> Option<u16> {
    let raw = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([*raw.first()?, *raw.get(1)?]))
}

fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    let raw = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([
        *raw.first()?,
        *raw.get(1)?,
        *raw.get(2)?,
        *raw.get(3)?,
    ]))
}

fn read_at(file: &mut File, offset: u64, length: usize) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut buffer = vec![0; length];
    file.read_exact(&mut buffer).ok()?;
    Some(buffer)
}

struct Resources {
    bytes: Vec<u8>,
    base_rva: u32,
}

fn read_resources(file: &mut File) -> Option<Resources> {
    let dos = read_at(file, 0, 64)?;
    if dos.get(..2)? != b"MZ" {
        return None;
    }
    let pe_offset = u64::from(u32_at(&dos, 0x3C)?);
    let head = read_at(file, pe_offset, 24)?;
    if head.get(..4)? != b"PE\0\0" {
        return None;
    }
    let sections = usize::from(u16_at(&head, 6)?);
    let optional_size = usize::from(u16_at(&head, 20)?);
    if sections == 0 || sections > 96 || !(112..=1024).contains(&optional_size) {
        return None;
    }
    let optional = read_at(file, pe_offset + 24, optional_size)?;
    let directories = match u16_at(&optional, 0)? {
        0x10B => 96,
        0x20B => 112,
        _ => return None,
    };
    let directory_count = u32_at(&optional, directories - 4)?;
    if directory_count <= 2 {
        return None;
    }
    let rva = u32_at(&optional, directories + 16)?;
    let size = u32_at(&optional, directories + 20)?;
    if rva == 0 || size == 0 {
        return None;
    }
    let table = read_at(file, pe_offset + 24 + optional_size as u64, sections * 40)?;
    for section in table.chunks_exact(40) {
        let virtual_size = u32_at(section, 8)?;
        let virtual_address = u32_at(section, 12)?;
        let raw_size = u32_at(section, 16)?;
        let raw_pointer = u32_at(section, 20)?;
        let span = virtual_size.max(raw_size);
        let end = virtual_address.checked_add(span)?;
        if rva < virtual_address || rva >= end {
            continue;
        }
        let inside = rva - virtual_address;
        let available = raw_size.checked_sub(inside)?;
        let length = u64::from(size.min(available)).min(MAX_RESOURCE_BYTES);
        let bytes = read_at(
            file,
            u64::from(raw_pointer) + u64::from(inside),
            usize::try_from(length).ok()?,
        )?;
        return Some(Resources {
            bytes,
            base_rva: rva,
        });
    }
    None
}

fn entries(bytes: &[u8], directory: usize) -> Option<Vec<(u32, u32)>> {
    let named = usize::from(u16_at(bytes, directory.checked_add(12)?)?);
    let ids = usize::from(u16_at(bytes, directory.checked_add(14)?)?);
    let count = named.checked_add(ids)?;
    if count > MAX_ENTRIES {
        return None;
    }
    let mut found = Vec::with_capacity(count);
    for index in 0..count {
        let at = directory.checked_add(16)?.checked_add(index * 8)?;
        found.push((u32_at(bytes, at)?, u32_at(bytes, at.checked_add(4)?)?));
    }
    Some(found)
}

fn subdirectory(target: u32) -> Option<usize> {
    (target & 0x8000_0000 != 0).then(|| (target & 0x7FFF_FFFF) as usize)
}

fn find<'a>(resources: &'a Resources, kind: u32, name: Option<u32>) -> Option<&'a [u8]> {
    let bytes = &resources.bytes;
    let types = entries(bytes, 0)?;
    let (_, target) = types
        .into_iter()
        .find(|(id, target)| *id == kind && target & 0x8000_0000 != 0)?;
    let names = entries(bytes, subdirectory(target)?)?;
    let (_, target) = match name {
        Some(wanted) => names
            .into_iter()
            .find(|(id, target)| *id == wanted && target & 0x8000_0000 != 0)?,
        None => names
            .into_iter()
            .find(|(id, target)| id & 0x8000_0000 == 0 && target & 0x8000_0000 != 0)?,
    };
    let languages = entries(bytes, subdirectory(target)?)?;
    let (_, target) = languages.into_iter().next()?;
    if target & 0x8000_0000 != 0 {
        return None;
    }
    let entry = target as usize;
    let rva = u32_at(bytes, entry)?;
    let size = u32_at(bytes, entry.checked_add(4)?)? as usize;
    let start = rva.checked_sub(resources.base_rva)? as usize;
    bytes.get(start..start.checked_add(size)?)
}

struct GroupEntry {
    side: u32,
    bits: u16,
    id: u16,
}

fn best_entry(group: &[u8]) -> Option<GroupEntry> {
    if u16_at(group, 2)? != 1 {
        return None;
    }
    let count = usize::from(u16_at(group, 4)?);
    let mut best: Option<GroupEntry> = None;
    for index in 0..count.min(64) {
        let at = 6 + index * 14;
        let width = u32::from(*group.get(at)?);
        let height = u32::from(*group.get(at + 1)?);
        let width = if width == 0 { 256 } else { width };
        let height = if height == 0 { 256 } else { height };
        if width != height || width > MAX_ICON_SIDE {
            continue;
        }
        let candidate = GroupEntry {
            side: width,
            bits: u16_at(group, at + 6)?,
            id: u16_at(group, at + 12)?,
        };
        let better = best
            .as_ref()
            .is_none_or(|current| (candidate.side, candidate.bits) > (current.side, current.bits));
        if better {
            best = Some(candidate);
        }
    }
    best
}

pub(crate) fn valid_png(bytes: &[u8]) -> bool {
    if bytes.len() > MAX_ICON_BYTES || !bytes.starts_with(&PNG_SIGNATURE) {
        return false;
    }
    let Ok(reader) = png::Decoder::new(Cursor::new(bytes)).read_info() else {
        return false;
    };
    let info = reader.info();
    (1..=MAX_ICON_SIDE).contains(&info.width) && (1..=MAX_ICON_SIDE).contains(&info.height)
}

fn dib_to_png(data: &[u8]) -> Option<Vec<u8>> {
    if u32_at(data, 0)? < 40 {
        return None;
    }
    let width = u32_at(data, 4)?;
    let height = u32_at(data, 8)? / 2;
    let bits = usize::from(u16_at(data, 14)?);
    if u32_at(data, 16)? != 0
        || !(1..=MAX_ICON_SIDE).contains(&width)
        || !(1..=MAX_ICON_SIDE).contains(&height)
    {
        return None;
    }
    let header = u32_at(data, 0)? as usize;
    let (columns, rows) = (width as usize, height as usize);
    let palette_len = match bits {
        4 | 8 => {
            let used = u32_at(data, 32)? as usize;
            if used == 0 {
                1 << bits
            } else {
                used.min(1 << bits)
            }
        }
        24 | 32 => 0,
        _ => return None,
    };
    let palette = data.get(header..header.checked_add(palette_len * 4)?)?;
    let pixels_at = header + palette_len * 4;
    let xor_stride = (columns * bits).div_ceil(32) * 4;
    let and_stride = columns.div_ceil(32) * 4;
    let xor = data.get(pixels_at..pixels_at.checked_add(xor_stride * rows)?)?;
    let and_at = pixels_at + xor_stride * rows;
    let mask = data.get(and_at..and_at.checked_add(and_stride * rows)?);
    let mut rgba = vec![0u8; columns * rows * 4];
    let mut any_alpha = false;
    for row in 0..rows {
        let source = xor.get((rows - 1 - row) * xor_stride..)?;
        for column in 0..columns {
            let (blue, green, red, alpha) = match bits {
                32 => {
                    let at = column * 4;
                    (
                        *source.get(at)?,
                        *source.get(at + 1)?,
                        *source.get(at + 2)?,
                        *source.get(at + 3)?,
                    )
                }
                24 => {
                    let at = column * 3;
                    (
                        *source.get(at)?,
                        *source.get(at + 1)?,
                        *source.get(at + 2)?,
                        255,
                    )
                }
                8 => {
                    let color = palette.get(usize::from(*source.get(column)?) * 4..)?;
                    (*color.first()?, *color.get(1)?, *color.get(2)?, 255)
                }
                _ => {
                    let byte = *source.get(column / 2)?;
                    let index = if column % 2 == 0 {
                        byte >> 4
                    } else {
                        byte & 15
                    };
                    let color = palette.get(usize::from(index) * 4..)?;
                    (*color.first()?, *color.get(1)?, *color.get(2)?, 255)
                }
            };
            any_alpha |= alpha != 0;
            let target = (row * columns + column) * 4;
            rgba.get_mut(target..target + 4)?
                .copy_from_slice(&[red, green, blue, alpha]);
        }
    }
    if bits != 32 || !any_alpha {
        for row in 0..rows {
            let mask_row = mask.and_then(|mask| mask.get((rows - 1 - row) * and_stride..));
            for column in 0..columns {
                let hidden = mask_row
                    .and_then(|line| line.get(column / 8))
                    .is_some_and(|byte| byte >> (7 - column % 8) & 1 == 1);
                let target = (row * columns + column) * 4 + 3;
                if bits == 32 {
                    *rgba.get_mut(target)? = if hidden { 0 } else { 255 };
                } else if hidden {
                    *rgba.get_mut(target)? = 0;
                }
            }
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&rgba).ok()?;
    writer.finish().ok()?;
    Some(out)
}

fn image_to_png(data: &[u8]) -> Option<Vec<u8>> {
    let png = if data.starts_with(&PNG_SIGNATURE) {
        data.to_vec()
    } else {
        dib_to_png(data)?
    };
    valid_png(&png).then_some(png)
}

fn icon_from_resources(resources: &Resources) -> Option<Vec<u8>> {
    let group = find(resources, RT_GROUP_ICON, None)?;
    let entry = best_entry(group)?;
    let image = find(resources, RT_ICON, Some(u32::from(entry.id)))?;
    image_to_png(image)
}

pub(crate) fn icon_from_exe(path: &Path) -> Option<Vec<u8>> {
    let mut file = File::open(path).ok()?;
    icon_from_resources(&read_resources(&mut file)?)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) mod tests {
    use super::*;

    fn put32(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn put16(bytes: &mut [u8], at: usize, value: u16) {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(rgba).unwrap();
        writer.finish().unwrap();
        out
    }

    pub(crate) fn dib_2x2() -> Vec<u8> {
        let mut dib = vec![0u8; 40 + 16 + 8];
        put32(&mut dib, 0, 40);
        put32(&mut dib, 4, 2);
        put32(&mut dib, 8, 4);
        put16(&mut dib, 12, 1);
        put16(&mut dib, 14, 32);
        // bottom row first: blue, green | top row: red, white
        dib[40..44].copy_from_slice(&[255, 0, 0, 255]);
        dib[44..48].copy_from_slice(&[0, 255, 0, 255]);
        dib[48..52].copy_from_slice(&[0, 0, 255, 255]);
        dib[52..56].copy_from_slice(&[255, 255, 255, 255]);
        dib
    }

    pub(crate) fn exe_with_icon(image: &[u8], width: u8) -> Vec<u8> {
        const SECTION_RVA: u32 = 0x1000;
        let mut resource = vec![0u8; 180];
        put16(&mut resource, 14, 2);
        put32(&mut resource, 16, RT_ICON);
        put32(&mut resource, 20, 0x8000_0000 | 32);
        put32(&mut resource, 24, RT_GROUP_ICON);
        put32(&mut resource, 28, 0x8000_0000 | 96);
        put16(&mut resource, 32 + 14, 1);
        put32(&mut resource, 32 + 16, 1);
        put32(&mut resource, 32 + 20, 0x8000_0000 | 56);
        put16(&mut resource, 56 + 14, 1);
        put32(&mut resource, 56 + 16, 0x409);
        put32(&mut resource, 56 + 20, 80);
        put32(&mut resource, 80, SECTION_RVA + 180);
        put32(&mut resource, 84, image.len() as u32);
        put16(&mut resource, 96 + 14, 1);
        put32(&mut resource, 96 + 16, 1);
        put32(&mut resource, 96 + 20, 0x8000_0000 | 120);
        put16(&mut resource, 120 + 14, 1);
        put32(&mut resource, 120 + 16, 0x409);
        put32(&mut resource, 120 + 20, 144);
        put32(&mut resource, 144, SECTION_RVA + 160);
        put32(&mut resource, 148, 20);
        put16(&mut resource, 162, 1);
        put16(&mut resource, 164, 1);
        resource[166] = width;
        resource[167] = width;
        put16(&mut resource, 172, 32);
        put32(&mut resource, 174, image.len() as u32);
        put16(&mut resource, 178, 1);
        resource.extend_from_slice(image);

        let mut exe = vec![0u8; 0x200];
        exe[..2].copy_from_slice(b"MZ");
        put32(&mut exe, 0x3C, 0x40);
        exe[0x40..0x44].copy_from_slice(b"PE\0\0");
        put16(&mut exe, 0x46, 1);
        put16(&mut exe, 0x54, 240);
        let optional = 0x58;
        put16(&mut exe, optional, 0x20B);
        put32(&mut exe, optional + 108, 16);
        put32(&mut exe, optional + 112 + 16, SECTION_RVA);
        put32(&mut exe, optional + 112 + 20, resource.len() as u32);
        let section = optional + 240;
        exe[section..section + 5].copy_from_slice(b".rsrc");
        put32(&mut exe, section + 8, resource.len() as u32);
        put32(&mut exe, section + 12, SECTION_RVA);
        put32(&mut exe, section + 16, resource.len() as u32);
        put32(&mut exe, section + 20, 0x200);
        exe.extend_from_slice(&resource);
        exe
    }

    fn extract(exe: &[u8]) -> Option<Vec<u8>> {
        let path = std::env::temp_dir().join(format!(
            "mako-pe-icon-{}-{}.exe",
            std::process::id(),
            exe.len()
        ));
        std::fs::write(&path, exe).unwrap();
        let result = icon_from_exe(&path);
        std::fs::remove_file(path).unwrap();
        result
    }

    fn decode(png: &[u8]) -> (u32, u32, Vec<u8>) {
        let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buffer).unwrap();
        (
            info.width,
            info.height,
            buffer[..info.buffer_size()].to_vec(),
        )
    }

    #[test]
    fn converts_a_bitmap_icon_to_png() {
        let png = extract(&exe_with_icon(&dib_2x2(), 2)).unwrap();
        let (width, height, pixels) = decode(&png);
        assert_eq!((width, height), (2, 2));
        assert_eq!(&pixels[..4], &[255, 0, 0, 255]);
        assert_eq!(&pixels[4..8], &[255, 255, 255, 255]);
        assert_eq!(&pixels[8..12], &[0, 0, 255, 255]);
        assert_eq!(&pixels[12..16], &[0, 255, 0, 255]);
    }

    #[test]
    fn passes_a_png_icon_through() {
        let source = encode_png(2, 2, &[9; 16]);
        assert_eq!(extract(&exe_with_icon(&source, 2)).unwrap(), source);
    }

    #[test]
    fn mask_hides_pixels_when_alpha_is_empty() {
        let mut dib = dib_2x2();
        for pixel in 0..4 {
            dib[40 + pixel * 4 + 3] = 0;
        }
        dib[56] = 0b1000_0000;
        let png = dib_to_png(&dib).unwrap();
        let (_, _, pixels) = decode(&png);
        assert_eq!(pixels[3], 255);
        assert_eq!(pixels[7], 255);
        assert_eq!(pixels[11], 0);
    }

    #[test]
    fn refuses_icons_larger_than_256() {
        let big = encode_png(300, 300, &vec![0; 300 * 300 * 4]);
        assert!(extract(&exe_with_icon(&big, 0)).is_none());
        assert!(!valid_png(&big));
    }

    #[test]
    fn refuses_files_that_are_not_executables() {
        assert!(extract(b"not an executable at all, just some text").is_none());
        let mut broken = exe_with_icon(&dib_2x2(), 2);
        broken.truncate(0x230);
        assert!(extract(&broken).is_none());
    }

    #[test]
    fn rejects_unknown_png_bytes() {
        assert!(!valid_png(b"hello"));
        assert!(valid_png(&encode_png(4, 4, &[0; 64])));
    }
}
