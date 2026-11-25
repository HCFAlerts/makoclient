use crate::{BUILTIN, COSMETICS, ModConfig, RECONNECT};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerFeature {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub default_on: bool,
}

pub const OTHER_FEATURES: &[ServerFeature] = &[
    ServerFeature {
        id: RECONNECT,
        name: "Reconnect button",
        description: "Shows a Reconnect button on the Connection Lost and Failed to connect screens. The player has no setting for it.",
        default_on: true,
    },
    ServerFeature {
        id: COSMETICS,
        name: "Mako cosmetics",
        description: "Shows Mako capes on players, the Mako icon on name tags and in the tab list, and the player's own name tag in third person, and asks the Mako backend which players on the server use Mako and which capes they wear. The player's pick stays saved.",
        default_on: true,
    },
];

pub fn control_ids() -> impl Iterator<Item = &'static str> {
    BUILTIN
        .iter()
        .map(|m| m.id)
        .chain(OTHER_FEATURES.iter().map(|f| f.id))
}

pub fn server_features() -> Vec<ServerFeature> {
    let defaults = ModConfig::default();
    BUILTIN
        .iter()
        .map(|m| ServerFeature {
            id: m.id,
            name: m.name,
            description: m.description,
            default_on: defaults.enabled(m.id),
        })
        .chain(OTHER_FEATURES.iter().copied())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::path::PathBuf;

    use super::*;
    use crate::control::{self, ServerPolicy, valid_id};

    fn default_label(feature: &ServerFeature) -> &'static str {
        if feature.default_on { "On" } else { "Off" }
    }

    fn markdown_table() -> String {
        let mut out =
            String::from("| Id | Name | What it does | Default |\n| --- | --- | --- | --- |\n");
        for f in server_features() {
            out.push_str(&format!(
                "| `{}` | {} | {} | {} |\n",
                f.id,
                f.name,
                f.description,
                default_label(&f)
            ));
        }
        out
    }

    fn escape_html(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                _ => out.push(c),
            }
        }
        out
    }

    fn html_rows() -> String {
        let mut out = String::new();
        for f in server_features() {
            out.push_str(&format!(
                "        <tr><td><code>{}</code></td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                escape_html(f.id),
                escape_html(f.name),
                escape_html(f.description),
                default_label(&f)
            ));
        }
        out
    }

    const UPDATE_ENV: &str = "MAKO_UPDATE_FEATURE_LIST";
    const START: &str = "<!-- server-features:start -->\n";
    const END: &str = "<!-- server-features:end -->";

    fn repo_file(path: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path)
    }

    fn check_generated(path: &str, generated: &str) {
        let file = repo_file(path);
        let Ok(text) = std::fs::read_to_string(&file) else {
            panic!("cannot read {}", file.display());
        };
        let (Some(start), Some(end)) = (text.find(START), text.find(END)) else {
            panic!("{path} has no {START:?} ... {END:?} block");
        };
        let block = start + START.len();
        assert!(block <= end, "{path}: markers out of order");
        if std::env::var_os(UPDATE_ENV).is_some() {
            let updated = format!("{}{generated}{}", &text[..block], &text[end..]);
            if updated != text
                && let Err(error) = std::fs::write(&file, updated)
            {
                panic!("cannot write {}: {error}", file.display());
            }
            return;
        }
        assert_eq!(
            &text[block..end],
            generated,
            "{path} is out of date; run `{UPDATE_ENV}=1 cargo test -p mako-mods features`"
        );
    }

    #[test]
    fn every_mod_is_off_by_default_and_has_a_server_control_id() {
        let defaults = ModConfig::default();
        let ids: Vec<_> = control_ids().collect();
        let unique: HashSet<_> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len());
        assert_eq!(ids.len(), BUILTIN.len() + OTHER_FEATURES.len());
        for info in BUILTIN {
            assert!(!defaults.enabled(info.id), "{} is on by default", info.id);
            assert!(
                valid_id(info.id) && info.id != control::ALL,
                "{} has no valid control id",
                info.id
            );
            assert!(ids.contains(&info.id), "{} is not announced", info.id);
            assert!(!info.name.is_empty() && !info.description.is_empty());
        }
        for feature in server_features() {
            let mut policy = ServerPolicy::default();
            policy.receive(
                control::CHANNEL,
                br#"{"v":1,"type":"reset"}"#,
                control_ids(),
            );
            assert!(policy.allows(feature.id));
            let message = format!(r#"{{"v":1,"type":"disable","mods":["{}"]}}"#, feature.id);
            let received = policy.receive(control::CHANNEL, message.as_bytes(), control_ids());
            assert!(received.error.is_none(), "{}", feature.id);
            assert!(
                !policy.allows(feature.id),
                "{} cannot be disabled",
                feature.id
            );
        }
    }

    #[test]
    fn hello_lists_every_feature() {
        let mut policy = ServerPolicy::default();
        let received = policy.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"reset"}"#,
            control_ids(),
        );
        let Some(hello) = received
            .replies
            .iter()
            .find(|r| r.channel == control::CHANNEL)
        else {
            panic!("no hello");
        };
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(&hello.data) else {
            panic!("hello is not JSON");
        };
        let listed: Vec<&str> = value["mods"]
            .as_array()
            .map(|list| list.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();
        assert_eq!(listed, control_ids().collect::<Vec<_>>());
    }

    #[test]
    fn public_feature_list_matches_the_registry() {
        check_generated("docs/server-control-features.md", &markdown_table());
        check_generated("web/server-control.html", &html_rows());
    }

    #[test]
    fn protocol_doc_lists_every_feature() {
        let file = repo_file("docs/16-server-mod-control.md");
        let Ok(text) = std::fs::read_to_string(&file) else {
            panic!("cannot read {}", file.display());
        };
        let Some(section) = text.split("## Built-in mod ids").nth(1) else {
            panic!("no Built-in mod ids section");
        };
        let section = section.split("\n## ").next().unwrap_or_default();
        let listed: HashSet<&str> = section
            .lines()
            .filter_map(|line| line.strip_prefix("| `"))
            .filter_map(|rest| rest.split('`').next())
            .collect();
        let expected: HashSet<&str> = BUILTIN.iter().map(|m| m.id).collect();
        assert_eq!(listed, expected);
    }

    #[test]
    fn html_rows_are_escaped() {
        assert_eq!(escape_html("a<b>&\"c"), "a&lt;b&gt;&amp;&quot;c");
    }
}
