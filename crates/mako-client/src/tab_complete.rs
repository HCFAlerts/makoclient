use crate::hud::MAX_CHAT_CHARS;

#[derive(Debug, Default)]
pub struct TabCompletion {
    pending: bool,
    word_start: usize,
    matches: Vec<String>,
    index: usize,
}

impl TabCompletion {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn matches(&self) -> &[String] {
        &self.matches
    }

    pub fn tab(&mut self, text: &mut String) -> bool {
        if self.pending {
            return false;
        }
        if !self.matches.is_empty() {
            self.index = (self.index + 1) % self.matches.len();
            replace_word(text, self.word_start, &self.matches[self.index]);
            return false;
        }
        self.word_start = word_start(text);
        self.pending = true;
        true
    }

    pub fn complete(&mut self, text: &mut String, matches: Vec<String>) -> bool {
        if !self.pending {
            return false;
        }
        self.pending = false;
        if matches.is_empty() {
            return false;
        }
        self.index = 0;
        replace_word(text, self.word_start, &matches[0]);
        let list = matches.len() > 1;
        self.matches = matches;
        list
    }
}

fn word_start(text: &str) -> usize {
    text.rfind(' ').map_or(0, |i| i + 1)
}

fn replace_word(text: &mut String, start: usize, word: &str) {
    text.truncate(start);
    let room = MAX_CHAT_CHARS - text.chars().count();
    text.extend(word.chars().take(room));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_tab_requests_and_only_one_request_is_in_flight() {
        let mut completion = TabCompletion::default();
        let mut text = "/give Not".to_string();
        assert!(completion.tab(&mut text));
        assert_eq!(text, "/give Not");
        assert!(!completion.tab(&mut text));
        assert!(!completion.tab(&mut text));
        assert_eq!(text, "/give Not");
        assert!(completion.complete(&mut text, vec!["Notch".into(), "Notchbot".into()]));
        assert_eq!(text, "/give Notch");
    }

    #[test]
    fn response_replaces_the_last_word() {
        let mut completion = TabCompletion::default();
        let mut text = "/give Not".to_string();
        completion.tab(&mut text);
        assert!(completion.complete(&mut text, vec!["Notch".into(), "Notchbot".into()]));
        assert_eq!(text, "/give Notch");

        let mut text = "/give ".to_string();
        completion.reset();
        completion.tab(&mut text);
        assert!(!completion.complete(&mut text, vec!["apple".into()]));
        assert_eq!(text, "/give apple");

        let mut text = String::new();
        completion.reset();
        completion.tab(&mut text);
        completion.complete(&mut text, vec!["/help".into()]);
        assert_eq!(text, "/help");
    }

    #[test]
    fn cycling_wraps_around_the_match_list() {
        let mut completion = TabCompletion::default();
        let mut text = "/x fo".to_string();
        assert!(completion.tab(&mut text));
        completion.complete(&mut text, vec!["foo".into(), "foobar".into(), "baz".into()]);
        assert_eq!(text, "/x foo");
        assert!(!completion.tab(&mut text));
        assert_eq!(text, "/x foobar");
        assert!(!completion.tab(&mut text));
        assert_eq!(text, "/x baz");
        assert!(!completion.tab(&mut text));
        assert_eq!(text, "/x foo");
    }

    #[test]
    fn cycling_keeps_the_original_word_start() {
        let mut completion = TabCompletion::default();
        let mut text = "/x ab".to_string();
        completion.tab(&mut text);
        completion.complete(&mut text, vec!["a b".into(), "c".into()]);
        assert_eq!(text, "/x a b");
        completion.tab(&mut text);
        assert_eq!(text, "/x c");
        completion.tab(&mut text);
        assert_eq!(text, "/x a b");
    }

    #[test]
    fn typing_resets_the_cycle() {
        let mut completion = TabCompletion::default();
        let mut text = "/give Not".to_string();
        completion.tab(&mut text);
        completion.complete(&mut text, vec!["Notch".into(), "Notchbot".into()]);
        completion.reset();
        text.push('x');
        assert!(completion.tab(&mut text));
        assert_eq!(text, "/give Notchx");
        completion.complete(&mut text, vec!["Other".into()]);
        assert_eq!(text, "/give Other");
    }

    #[test]
    fn stale_responses_are_ignored() {
        let mut completion = TabCompletion::default();
        let mut text = "/give Not".to_string();
        assert!(!completion.complete(&mut text, vec!["Notch".into()]));
        assert_eq!(text, "/give Not");
        completion.tab(&mut text);
        completion.reset();
        assert!(!completion.complete(&mut text, vec!["Notch".into()]));
        assert_eq!(text, "/give Not");
    }

    #[test]
    fn empty_matches_leave_the_text_alone_and_allow_a_new_request() {
        let mut completion = TabCompletion::default();
        let mut text = "/give Not".to_string();
        assert!(completion.tab(&mut text));
        assert!(!completion.complete(&mut text, Vec::new()));
        assert_eq!(text, "/give Not");
        assert!(completion.tab(&mut text));
    }

    #[test]
    fn completed_text_stays_within_the_chat_limit() {
        let mut completion = TabCompletion::default();
        let mut text = format!("{} b", "a".repeat(95));
        completion.tab(&mut text);
        completion.complete(&mut text, vec!["c".repeat(50)]);
        assert_eq!(text.chars().count(), MAX_CHAT_CHARS);
        assert!(text.starts_with(&format!("{} ", "a".repeat(95))));
        assert!(text.ends_with("cccc"));
    }

    #[test]
    fn unicode_words_are_replaced_on_char_boundaries() {
        let mut completion = TabCompletion::default();
        let mut text = "héllo wör".to_string();
        completion.tab(&mut text);
        completion.complete(&mut text, vec!["wörld".into()]);
        assert_eq!(text, "héllo wörld");
        completion.tab(&mut text);
        assert_eq!(text, "héllo wörld");
    }
}
