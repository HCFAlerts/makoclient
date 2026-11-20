fn split_line(line: &str) -> (&str, &str) {
    let ending = if line.ends_with("\r\n") {
        2
    } else {
        usize::from(line.ends_with('\n'))
    };
    line.split_at(line.len() - ending)
}

pub(crate) fn option_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .rev()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| *name == key)
        .map(|(_, value)| value)
}

pub(crate) fn same_value(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim(), b.trim());
    if a == b {
        return true;
    }
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => x.is_finite() && x == y,
        _ => false,
    }
}

pub(crate) fn merge_options(text: &str, updates: &[(String, String)]) -> String {
    let mut out = String::with_capacity(text.len() + updates.len() * 24);
    let mut written = vec![false; updates.len()];
    for line in text.split_inclusive('\n') {
        let (body, ending) = split_line(line);
        let update = body.split_once(':').and_then(|(key, _)| {
            updates
                .iter()
                .position(|(name, _)| name == key)
                .map(|index| (key, index))
        });
        match update {
            Some((key, index)) => {
                written[index] = true;
                out.push_str(key);
                out.push(':');
                out.push_str(&updates[index].1);
                out.push_str(ending);
            }
            None => out.push_str(line),
        }
    }
    let mut needs_break = !out.is_empty() && !out.ends_with('\n');
    for ((key, value), done) in updates.iter().zip(written) {
        if done {
            continue;
        }
        if needs_break {
            out.push('\n');
            needs_break = false;
        }
        out.push_str(key);
        out.push(':');
        out.push_str(value);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn updates(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn matching_keys_are_replaced_in_place_and_new_keys_are_appended() {
        let text = "version:47\nfov:70\n# note\nrenderDistance:8\nkey_key.jump:57\n";
        let merged = merge_options(
            text,
            &updates(&[("renderDistance", "12"), ("fov", "95"), ("gamma", "1")]),
        );
        assert_eq!(
            merged,
            "version:47\nfov:95\n# note\nrenderDistance:12\nkey_key.jump:57\ngamma:1\n"
        );
    }

    #[test]
    fn line_endings_and_a_missing_last_break_are_kept() {
        assert_eq!(
            merge_options("fov:70\r\nmaxFps:120", &updates(&[("fov", "90")])),
            "fov:90\r\nmaxFps:120"
        );
        assert_eq!(
            merge_options("maxFps:120", &updates(&[("fov", "90")])),
            "maxFps:120\nfov:90\n"
        );
        assert_eq!(merge_options("", &updates(&[("fov", "90")])), "fov:90\n");
    }

    #[test]
    fn duplicate_keys_are_all_replaced_and_the_last_value_counts() {
        let text = "fov:60\nfov:80\n";
        assert_eq!(option_value(text, "fov"), Some("80"));
        assert_eq!(
            merge_options(text, &updates(&[("fov", "90")])),
            "fov:90\nfov:90\n"
        );
        assert_eq!(option_value(text, "gamma"), None);
    }

    #[test]
    fn numbers_compare_by_value() {
        assert!(same_value("70", "70.0"));
        assert!(same_value(" true", "true"));
        assert!(!same_value("70", "71"));
        assert!(!same_value("fast", "true"));
    }
}
