use std::collections::BTreeSet;

const MAIN: &str = include_str!("main.rs");
const BUILD: &str = include_str!("../build.rs");
const CAPABILITY: &str = include_str!("../capabilities/main.json");

fn handler_commands() -> BTreeSet<String> {
    let start = MAIN
        .find("generate_handler![")
        .expect("main.rs registers a handler")
        + "generate_handler![".len();
    let end = start + MAIN[start..].find(']').expect("handler list ends");
    MAIN[start..end]
        .split(',')
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

fn manifest_commands() -> BTreeSet<String> {
    let start = BUILD
        .find("const COMMANDS: &[&str] = &[")
        .expect("build.rs lists commands");
    let end = start + BUILD[start..].find("];").expect("command list ends");
    BUILD[start..end]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn permission_name(command: &str) -> String {
    format!("allow-{}", command.replace('_', "-"))
}

fn capability_permissions() -> BTreeSet<String> {
    let capability: serde_json::Value =
        serde_json::from_str(CAPABILITY).expect("capability is valid JSON");
    capability["permissions"]
        .as_array()
        .expect("capability lists permissions")
        .iter()
        .filter_map(|permission| permission.as_str().map(str::to_owned))
        .collect()
}

#[test]
fn every_handler_command_is_in_the_app_manifest() {
    let handler = handler_commands();
    let manifest = manifest_commands();
    assert!(!handler.is_empty());
    assert_eq!(
        handler.difference(&manifest).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "handler commands missing from COMMANDS in build.rs"
    );
    assert_eq!(
        manifest.difference(&handler).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "COMMANDS in build.rs lists commands the handler does not register"
    );
}

#[test]
fn every_handler_command_is_allowed_by_the_capability() {
    let permissions = capability_permissions();
    let missing: Vec<String> = handler_commands()
        .iter()
        .map(|name| permission_name(name))
        .filter(|permission| !permissions.contains(permission))
        .collect();
    assert!(
        missing.is_empty(),
        "capabilities/main.json is missing {missing:?}"
    );
}

#[test]
fn the_capability_allows_no_unknown_command() {
    let known: BTreeSet<String> = handler_commands()
        .iter()
        .map(|name| permission_name(name))
        .collect();
    let unknown: Vec<String> = capability_permissions()
        .into_iter()
        .filter(|permission| permission.starts_with("allow-") && !known.contains(permission))
        .collect();
    assert!(
        unknown.is_empty(),
        "capabilities/main.json allows commands that do not exist: {unknown:?}"
    );
}
