use std::borrow::Cow;

pub const DEFAULT_NICK: &str = "You";
pub const MAX_NICK_CHARS: usize = 16;

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn starts_word(before: &str) -> bool {
    let Some(last) = before.chars().next_back() else {
        return true;
    };
    if !is_name_char(last) {
        return true;
    }
    let rest = &before[..before.len() - last.len_utf8()];
    rest.ends_with('§')
}

fn ends_word(after: &str) -> bool {
    after.chars().next().is_none_or(|c| !is_name_char(c))
}

pub fn clean_nick_text(text: &str, max: usize) -> String {
    let mut kept = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else if !c.is_control() {
            kept.push(c);
        }
    }
    kept.trim().chars().take(max).collect()
}

pub fn replace_name<'a>(text: &'a str, name: &str, replacement: &str) -> Cow<'a, str> {
    if name.is_empty() || !text.contains(name) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut changed = false;
    for (start, found) in text.match_indices(name) {
        let end = start + found.len();
        if !starts_word(&text[..start]) || !ends_word(&text[end..]) {
            continue;
        }
        out.push_str(&text[last..start]);
        out.push_str(replacement);
        last = end;
        changed = true;
    }
    if !changed {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[last..]);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_the_whole_name_everywhere_in_the_line() {
        assert_eq!(replace_name("<Notch> hi", "Notch", "You"), "<You> hi");
        assert_eq!(
            replace_name("Notch hit Notch", "Notch", "You"),
            "You hit You"
        );
        assert_eq!(replace_name("Notch", "Notch", "Me"), "Me");
    }

    #[test]
    fn leaves_words_that_only_contain_the_name_alone() {
        for text in [
            "Notchy", "NotchBot", "xNotch", "_Notch", "Notch_2", "Notch2", "čNotch", "Notchč",
            "NOTCH", "notch",
        ] {
            assert_eq!(replace_name(text, "Notch", "You"), text, "{text}");
        }
    }

    #[test]
    fn colour_and_format_codes_do_not_block_a_match() {
        assert_eq!(replace_name("§cNotch§r: gg", "Notch", "You"), "§cYou§r: gg");
        assert_eq!(replace_name("§lNotch", "Notch", "You"), "§lYou");
        assert_eq!(replace_name("§aNotch§7 won", "Notch", "You"), "§aYou§7 won");
        assert_eq!(replace_name("§aNotchy", "Notch", "You"), "§aNotchy");
    }

    #[test]
    fn empty_names_and_missing_names_borrow_the_input() {
        assert!(matches!(
            replace_name("hello", "", "You"),
            Cow::Borrowed("hello")
        ));
        assert!(matches!(
            replace_name("hello", "Notch", "You"),
            Cow::Borrowed("hello")
        ));
        assert!(matches!(
            replace_name("Notchy", "Notch", "You"),
            Cow::Borrowed("Notchy")
        ));
    }

    #[test]
    fn nick_text_drops_codes_controls_and_extra_length() {
        assert_eq!(clean_nick_text("  §aYou\n  ", 16), "You");
        assert_eq!(clean_nick_text("abcdef", 3), "abc");
        assert_eq!(clean_nick_text("§§", 16), "");
    }

    #[test]
    fn name_is_matched_case_sensitively_and_at_text_edges() {
        assert_eq!(replace_name("Notch", "notch", "You"), "Notch");
        assert_eq!(replace_name("Notch:Notch.", "Notch", "You"), "You:You.");
    }
}
