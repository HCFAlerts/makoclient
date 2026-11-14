use std::ops::Range;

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

fn is_colour_code(c: char) -> bool {
    matches!(c.to_ascii_lowercase(), '0'..='9' | 'a'..='f' | 'k'..='o' | 'r')
}

pub fn clean_nick_text(text: &str, max: usize) -> String {
    let mut kept = String::new();
    let mut count = 0;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            let Some(code) = chars.next().filter(|code| is_colour_code(*code)) else {
                continue;
            };
            if count + 2 > max {
                break;
            }
            kept.push('§');
            kept.push(code);
            count += 2;
        } else if !c.is_control() {
            if count + 1 > max {
                break;
            }
            kept.push(c);
            count += 1;
        }
    }
    kept.trim().to_string()
}

pub fn ampersand_to_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' && chars.peek().is_some_and(|next| is_colour_code(*next)) {
            out.push('§');
        } else {
            out.push(c);
        }
    }
    out
}

pub fn codes_to_ampersand(text: &str) -> String {
    text.replace('§', "&")
}

pub fn name_matches(text: &str, name: &str) -> Vec<Range<usize>> {
    if name.is_empty() {
        return Vec::new();
    }
    text.match_indices(name)
        .filter(|(start, found)| {
            let end = start + found.len();
            starts_word(&text[..*start]) && ends_word(&text[end..])
        })
        .map(|(start, found)| start..start + found.len())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replaced(text: &str, name: &str, replacement: &str) -> String {
        let mut out = String::new();
        let mut last = 0;
        for range in name_matches(text, name) {
            out.push_str(&text[last..range.start]);
            out.push_str(replacement);
            last = range.end;
        }
        out.push_str(&text[last..]);
        out
    }

    #[test]
    fn replaces_the_whole_name_everywhere_in_the_line() {
        assert_eq!(replaced("<Notch> hi", "Notch", "You"), "<You> hi");
        assert_eq!(replaced("Notch hit Notch", "Notch", "You"), "You hit You");
        assert_eq!(replaced("Notch", "Notch", "Me"), "Me");
    }

    #[test]
    fn leaves_words_that_only_contain_the_name_alone() {
        for text in [
            "Notchy", "NotchBot", "xNotch", "_Notch", "Notch_2", "Notch2", "čNotch", "Notchč",
            "NOTCH", "notch",
        ] {
            assert!(name_matches(text, "Notch").is_empty(), "{text}");
        }
    }

    #[test]
    fn colour_and_format_codes_do_not_block_a_match() {
        assert_eq!(replaced("§cNotch§r: gg", "Notch", "You"), "§cYou§r: gg");
        assert_eq!(replaced("§lNotch", "Notch", "You"), "§lYou");
        assert_eq!(replaced("§aNotch§7 won", "Notch", "You"), "§aYou§7 won");
        assert!(name_matches("§aNotchy", "Notch").is_empty());
    }

    #[test]
    fn empty_and_missing_names_match_nothing() {
        assert!(name_matches("hello", "").is_empty());
        assert!(name_matches("hello", "Notch").is_empty());
        assert!(name_matches("Notchy", "Notch").is_empty());
    }

    #[test]
    fn name_is_matched_case_sensitively_and_at_text_edges() {
        assert!(name_matches("Notch", "notch").is_empty());
        assert_eq!(replaced("Notch:Notch.", "Notch", "You"), "You:You.");
    }

    #[test]
    fn match_ranges_point_at_the_name() {
        assert_eq!(name_matches("Notch hit Notch", "Notch"), vec![0..5, 10..15]);
    }

    #[test]
    fn nick_text_keeps_colour_codes_and_drops_other_codes() {
        assert_eq!(clean_nick_text("  §aYou\n  ", 16), "§aYou");
        assert_eq!(clean_nick_text("§xYou§", 16), "You");
        assert_eq!(clean_nick_text("§§", 16), "");
        assert_eq!(clean_nick_text("§C§lYou", 16), "§C§lYou");
    }

    #[test]
    fn nick_text_limit_counts_a_colour_code_as_two_characters() {
        assert_eq!(clean_nick_text("abcdef", 3), "abc");
        assert_eq!(clean_nick_text("§aab", 3), "§aa");
        assert_eq!(clean_nick_text("ab§a", 3), "ab");
        assert_eq!(clean_nick_text("ab§a", 4), "ab§a");
    }

    #[test]
    fn ampersand_codes_become_section_signs_for_valid_codes_only() {
        assert_eq!(ampersand_to_codes("&cRed &&x &"), "§cRed &&x &");
        assert_eq!(ampersand_to_codes("&&c"), "&§c");
        assert_eq!(ampersand_to_codes("&Lbold"), "§Lbold");
        assert_eq!(ampersand_to_codes("&zz"), "&zz");
    }

    #[test]
    fn stored_codes_show_as_ampersands_in_the_editor() {
        assert_eq!(
            codes_to_ampersand(&ampersand_to_codes("&cYou&r")),
            "&cYou&r"
        );
    }
}
