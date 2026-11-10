use std::collections::HashMap;

use mako_render::{Color, rgb};
use serde_json::Value;

const MAX_DEPTH: usize = 32;
const MAX_SPANS: usize = 256;
const WHITE: u32 = 0xffffff;

const NAMED: [(&str, char, u32); 16] = [
    ("black", '0', 0x000000),
    ("dark_blue", '1', 0x0000aa),
    ("dark_green", '2', 0x00aa00),
    ("dark_aqua", '3', 0x00aaaa),
    ("dark_red", '4', 0xaa0000),
    ("dark_purple", '5', 0xaa00aa),
    ("gold", '6', 0xffaa00),
    ("gray", '7', 0xaaaaaa),
    ("dark_gray", '8', 0x555555),
    ("blue", '9', 0x5555ff),
    ("green", 'a', 0x55ff55),
    ("aqua", 'b', 0x55ffff),
    ("red", 'c', 0xff5555),
    ("light_purple", 'd', 0xff55ff),
    ("yellow", 'e', 0xffff55),
    ("white", 'f', 0xffffff),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub color: Color,
}

#[derive(Debug, Default)]
pub struct Translations {
    map: HashMap<String, String>,
}

impl Translations {
    pub fn parse(lang: &str) -> Self {
        let map = lang
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.trim().to_string(), v.to_string()))
            .collect();
        Self { map }
    }

    fn format(&self, key: &str, args: &[String]) -> String {
        let Some(pattern) = self.map.get(key) else {
            return if args.is_empty() {
                key.to_string()
            } else {
                format!("{key} {}", args.join(" "))
            };
        };
        let mut out = String::new();
        let mut next = 0;
        let mut chars = pattern.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            let mut digits = String::new();
            while let Some(d) = chars.peek().filter(|d| d.is_ascii_digit()) {
                digits.push(*d);
                chars.next();
            }
            if !digits.is_empty() && chars.peek() == Some(&'$') {
                chars.next();
            }
            match chars.next() {
                Some('s') | Some('d') => {
                    let index = digits
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| i.checked_sub(1))
                        .unwrap_or_else(|| {
                            next += 1;
                            next - 1
                        });
                    if let Some(arg) = args.get(index) {
                        out.push_str(arg);
                    }
                }
                Some('%') => out.push('%'),
                Some(other) => {
                    out.push('%');
                    out.push(other);
                }
                None => out.push('%'),
            }
        }
        out
    }
}

pub fn parse(json: &str, lang: &Translations) -> Vec<Span> {
    let value = serde_json::from_str::<Value>(json).unwrap_or(Value::String(json.to_string()));
    let mut spans = Vec::new();
    walk(&value, rgb(WHITE), lang, 0, &mut spans);
    spans.retain(|s| !s.text.is_empty());
    spans
}

pub fn plain(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

fn walk(value: &Value, inherited: Color, lang: &Translations, depth: usize, out: &mut Vec<Span>) {
    if depth > MAX_DEPTH || out.len() >= MAX_SPANS {
        return;
    }
    match value {
        Value::String(text) => push_legacy(text, inherited, out),
        Value::Array(items) => {
            for item in items {
                walk(item, inherited, lang, depth + 1, out);
            }
        }
        Value::Object(map) => {
            let color = map
                .get("color")
                .and_then(Value::as_str)
                .and_then(named)
                .unwrap_or(inherited);
            if let Some(text) = map.get("text").and_then(Value::as_str) {
                push_legacy(text, color, out);
            } else if let Some(key) = map.get("translate").and_then(Value::as_str) {
                let args: Vec<String> = map
                    .get("with")
                    .and_then(Value::as_array)
                    .map(|with| {
                        with.iter()
                            .map(|arg| {
                                let mut inner = Vec::new();
                                walk(arg, color, lang, depth + 1, &mut inner);
                                plain(&inner)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                push_legacy(&lang.format(key, &args), color, out);
            }
            if let Some(extra) = map.get("extra").and_then(Value::as_array) {
                for item in extra {
                    walk(item, color, lang, depth + 1, out);
                }
            }
        }
        Value::Number(n) => push_legacy(&n.to_string(), inherited, out),
        Value::Bool(b) => push_legacy(&b.to_string(), inherited, out),
        Value::Null => {}
    }
}

fn named(name: &str) -> Option<Color> {
    NAMED
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, _, c)| rgb(*c))
}

fn push_legacy(text: &str, base: Color, out: &mut Vec<Span>) {
    let mut color = base;
    let mut current = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '§' {
            current.push(c);
            continue;
        }
        let Some(code) = chars.next() else { break };
        let code = code.to_ascii_lowercase();
        if let Some((_, _, hex)) = NAMED.iter().find(|(_, k, _)| *k == code) {
            flush(&mut current, color, out);
            color = rgb(*hex);
        } else if code == 'r' {
            flush(&mut current, color, out);
            color = base;
        }
    }
    flush(&mut current, color, out);
}

fn flush(current: &mut String, color: Color, out: &mut Vec<Span>) {
    if current.is_empty() || out.len() >= MAX_SPANS {
        current.clear();
        return;
    }
    match out.last_mut() {
        Some(last) if last.color == color => last.text.push_str(current),
        _ => out.push(Span {
            text: std::mem::take(current),
            color,
        }),
    }
    current.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lang() -> Translations {
        Translations::parse(
            "# comment\nchat.type.text=<%s> %s\nmultiplayer.player.joined=%s joined the game\nswap=%2$s then %1$s\n",
        )
    }

    #[test]
    fn plain_and_extra_text() {
        let spans = parse(
            r#"{"text":"Hi ","extra":[{"text":"there","color":"red"}]}"#,
            &lang(),
        );
        assert_eq!(plain(&spans), "Hi there");
        assert_eq!(spans[1].color, rgb(0xff5555));
    }

    #[test]
    fn translations_fill_arguments() {
        let l = lang();
        let spans = parse(
            r#"{"translate":"chat.type.text","with":["Jan",{"text":"gg"}]}"#,
            &l,
        );
        assert_eq!(plain(&spans), "<Jan> gg");
        let spans = parse(
            r#"{"translate":"multiplayer.player.joined","with":["Bot"],"color":"yellow"}"#,
            &l,
        );
        assert_eq!(plain(&spans), "Bot joined the game");
        assert_eq!(spans[0].color, rgb(0xffff55));
        assert_eq!(
            plain(&parse(r#"{"translate":"swap","with":["a","b"]}"#, &l)),
            "b then a"
        );
        assert_eq!(
            plain(&parse(r#"{"translate":"unknown.key","with":["x"]}"#, &l)),
            "unknown.key x"
        );
    }

    #[test]
    fn legacy_codes_split_colors() {
        let spans = parse(r#""§aGreen §cRed §rWhite""#, &lang());
        assert_eq!(spans.len(), 3);
        assert_eq!(spans[0].text, "Green ");
        assert_eq!(spans[1].color, rgb(0xff5555));
        assert_eq!(spans[2].color, rgb(WHITE));
    }

    #[test]
    fn hostile_input_is_bounded() {
        let deep = "[".repeat(10_000) + &"]".repeat(10_000);
        assert!(parse(&deep, &lang()).len() <= MAX_SPANS);
        let not_json = parse("plain § text", &lang());
        assert_eq!(plain(&not_json), "plain text");
    }
}
