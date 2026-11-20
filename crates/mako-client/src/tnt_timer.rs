use std::fmt::Write;

pub fn label(fuse_ticks: f32, out: &mut String) -> u32 {
    let seconds = (fuse_ticks / 20.0).max(0.0);
    out.clear();
    let _ = write!(out, "{seconds:.1}");
    if seconds > 2.0 {
        0x55ff55
    } else if seconds > 1.0 {
        0xffff55
    } else {
        0xff5555
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_down_in_seconds_and_turns_red_near_the_end() {
        let mut text = String::new();
        assert_eq!(label(80.0, &mut text), 0x55ff55);
        assert_eq!(text, "4.0");
        assert_eq!(label(30.0, &mut text), 0xffff55);
        assert_eq!(text, "1.5");
        assert_eq!(label(10.0, &mut text), 0xff5555);
        assert_eq!(text, "0.5");
        label(-3.0, &mut text);
        assert_eq!(text, "0.0");
    }
}
