use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use mako_render::Screenshot;

const MAX_DUPLICATES: u32 = 1000;

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (year + i64::from(month <= 2), month, day)
}

pub fn file_stem(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let of_day = seconds.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}_{:02}.{:02}.{:02}",
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60
    )
}

pub fn unique_path(dir: &Path, stem: &str) -> Result<PathBuf> {
    let first = dir.join(format!("{stem}.png"));
    if !first.exists() {
        return Ok(first);
    }
    for n in 1..=MAX_DUPLICATES {
        let candidate = dir.join(format!("{stem}_{n}.png"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    bail!("too many screenshots with the same name")
}

pub fn write_png(path: &Path, shot: &Screenshot) -> Result<()> {
    let expected = shot.width as usize * shot.height as usize * 4;
    if shot.width == 0 || shot.height == 0 || shot.rgba.len() != expected {
        bail!("screenshot has an invalid size");
    }
    let (pixels, _) = shot.rgba.as_chunks::<4>();
    let rgb: Vec<u8> = pixels.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let file = File::create(path).with_context(|| format!("cannot create {}", path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), shot.width, shot.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().context("cannot write png header")?;
    writer
        .write_image_data(&rgb)
        .context("cannot write png data")?;
    Ok(())
}

pub fn save(dir: &Path, shot: &Screenshot, time: SystemTime) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    let path = unique_path(dir, &file_stem(time))?;
    write_png(&path, shot)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    #[test]
    fn names_follow_the_vanilla_pattern() {
        assert_eq!(file_stem(at(0)), "1970-01-01_00.00.00");
        assert_eq!(file_stem(at(951_827_696)), "2000-02-29_12.34.56");
        assert_eq!(file_stem(at(1_794_361_506)), "2026-11-11_01.45.06");
        assert_eq!(file_stem(at(4_107_542_399)), "2100-02-28_23.59.59");
        assert_eq!(file_stem(at(4_107_542_400)), "2100-03-01_00.00.00");
    }

    #[test]
    fn saved_files_are_valid_png_and_never_overwrite() {
        let dir = std::env::temp_dir().join(format!("mako-shot-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let shot = Screenshot {
            width: 2,
            height: 1,
            rgba: vec![255, 0, 0, 255, 0, 255, 0, 255],
        };
        let first = save(&dir, &shot, at(100)).unwrap();
        let second = save(&dir, &shot, at(100)).unwrap();
        assert_ne!(first, second);
        assert!(second.to_string_lossy().ends_with("_1.png"));
        let image = mako_assets::decode_png(&std::fs::read(&first).unwrap()).unwrap();
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.rgba[..4], [255, 0, 0, 255]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn invalid_screenshots_are_refused() {
        let bad = Screenshot {
            width: 4,
            height: 4,
            rgba: vec![0; 3],
        };
        assert!(write_png(Path::new("/nonexistent/x.png"), &bad).is_err());
        let empty = Screenshot {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        };
        assert!(write_png(Path::new("/nonexistent/x.png"), &empty).is_err());
    }
}
