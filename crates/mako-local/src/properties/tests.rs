use super::*;

#[test]
fn keeps_comments_and_updates_values_in_place() {
    let mut properties =
        Properties::parse("#Minecraft server properties\nmotd=Hi\nonline-mode=true\n");
    assert_eq!(properties.get("online-mode"), Some("true"));
    properties.set("online-mode", "false");
    properties.set("server-port", "25570");
    assert_eq!(
        properties.to_text(),
        "#Minecraft server properties\nmotd=Hi\nonline-mode=false\nserver-port=25570\n"
    );
    assert_eq!(Properties::parse(&properties.to_text()), properties);
}

#[test]
fn a_value_cannot_start_a_new_line() {
    let mut properties = Properties::default();
    properties.set("level-seed", "1\nonline-mode=true");
    assert_eq!(properties.to_text(), "level-seed=1online-mode=true\n");
    assert_eq!(properties.get("online-mode"), None);
}
