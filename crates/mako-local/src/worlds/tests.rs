use super::*;
use crate::eula::EulaStore;
use crate::testing::temp_dir;

fn store(name: &str) -> (WorldStore, PathBuf) {
    let dir = temp_dir(name);
    (WorldStore::new(dir.join("worlds")), dir)
}

fn world(name: &str) -> NewWorld {
    NewWorld {
        name: name.into(),
        ..NewWorld::default()
    }
}

fn props(dir: &std::path::Path, id: &str) -> Properties {
    Properties::load(&dir.join("worlds").join(id).join(PROPERTIES_FILE))
}

#[test]
fn creates_lists_renames_and_deletes() {
    let (store, dir) = store("worlds-basic");
    assert!(store.list().is_empty());
    let a = store.create(&world("Alpha"), 100).expect("create");
    let b = store.create(&world("Beta"), 200).expect("create");
    let again = store.create(&world("Alpha"), 300).expect("create");
    assert_eq!((a.id.as_str(), again.id.as_str()), ("Alpha", "Alpha-2"));
    let ids: Vec<_> = store.list().into_iter().map(|w| w.id).collect();
    assert_eq!(ids, ["Alpha-2", "Beta", "Alpha"]);
    store.mark_played(&b.id, 900).expect("played");
    let listed = store.list();
    assert_eq!(listed[0].id, "Beta");
    assert_eq!(listed[0].last_played_ms, Some(900));
    let renamed = store.rename(&a.id, "  Gamma  ").expect("rename");
    assert_eq!(renamed.name, "Gamma");
    assert_eq!(renamed.id, "Alpha");
    assert_eq!(store.get("Alpha").expect("get").name, "Gamma");
    store.delete("Alpha").expect("delete");
    assert!(store.get("Alpha").is_err());
    assert_eq!(store.list().len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn names_are_checked_and_folder_names_are_safe() {
    let (store, dir) = store("worlds-names");
    assert_eq!(
        store.create(&world("   "), 1).expect("blank").name,
        "New World"
    );
    assert!(store.create(&world("a\u{7}b"), 1).is_err());
    assert!(
        store
            .create(&world(&"x".repeat(MAX_NAME_CHARS + 1)), 1)
            .is_err()
    );
    assert_eq!(slug("a/b\\c:d"), "a_b_c_d");
    assert_eq!(slug("CON"), "_CON");
    assert_eq!(slug("nul.txt"), "_nul.txt");
    assert_eq!(slug("..hidden"), "_..hidden");
    assert_eq!(slug("trail. . "), "trail");
    assert_eq!(slug("???"), "___");
    assert!(slug(&"y".repeat(200)).len() <= MAX_SLUG_CHARS);
    let tricky = store.create(&world("../../escape"), 1).expect("tricky");
    assert!(!tricky.id.contains(['/', '\\']));
    assert!(dir.join("worlds").join(&tricky.id).is_dir());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn ids_from_outside_cannot_reach_other_folders() {
    let (store, dir) = store("worlds-ids");
    store.create(&world("Real"), 1).expect("create");
    std::fs::create_dir_all(dir.join("victim")).expect("victim");
    std::fs::write(dir.join("victim").join(META_FILE), "{}").expect("meta");
    for id in ["..", "../victim", "..\\victim", "", ".", "Real/..", "C:\\x"] {
        assert!(store.get(id).is_err(), "{id}");
        assert!(store.delete(id).is_err(), "{id}");
        assert!(store.rename(id, "x").is_err(), "{id}");
    }
    assert!(dir.join("victim").is_dir());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn settings_become_server_properties() {
    let (store, dir) = store("worlds-props");
    let new = NewWorld {
        name: "Hard".into(),
        seed: " 12345 ".into(),
        mode: GameMode::Hardcore,
        world_type: WorldType::Amplified,
        generate_structures: false,
        allow_cheats: true,
    };
    let info = store.create(&new, 5).expect("create");
    assert_eq!(info.seed, "12345");
    let properties = props(&dir, &info.id);
    assert_eq!(properties.get("level-seed"), Some("12345"));
    assert_eq!(properties.get("level-type"), Some("AMPLIFIED"));
    assert_eq!(properties.get("hardcore"), Some("true"));
    assert_eq!(properties.get("difficulty"), Some("3"));
    assert_eq!(properties.get("gamemode"), Some("0"));
    assert_eq!(properties.get("generate-structures"), Some("false"));
    let flat = NewWorld {
        mode: GameMode::Creative,
        world_type: WorldType::Flat,
        ..world("Flat")
    };
    let creative = store.create(&flat, 6).expect("create");
    let properties = props(&dir, &creative.id);
    assert_eq!(properties.get("gamemode"), Some("1"));
    assert_eq!(properties.get("level-type"), Some("FLAT"));
    assert_eq!(properties.get("difficulty"), Some("2"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_seed_with_a_line_break_is_refused() {
    let (store, dir) = store("worlds-seed");
    let new = NewWorld {
        seed: "1\nonline-mode=true".into(),
        ..world("Seed")
    };
    assert!(store.create(&new, 1).is_err());
    assert!(store.list().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn prepare_forces_a_local_offline_server_and_writes_the_eula() {
    let (store, dir) = store("worlds-prepare");
    let info = store.create(&world("Home"), 1).expect("create");
    let path = dir.join("worlds").join(&info.id).join(PROPERTIES_FILE);
    let mut edited = Properties::load(&path);
    edited.set("online-mode", "true");
    edited.set("server-ip", "0.0.0.0");
    edited.set("enable-rcon", "true");
    edited.set("max-tick-time", "60000");
    edited.save(&path).expect("save");
    let eula = EulaStore::new(dir.join("eula-accepted.json"));
    let proof = eula.accept().expect("accept");
    let (world_dir, loaded) = store.prepare(&info.id, 25999, &proof).expect("prepare");
    assert_eq!(loaded.id, info.id);
    let properties = Properties::load(&path);
    assert_eq!(properties.get("online-mode"), Some("false"));
    assert_eq!(properties.get("server-ip"), Some("127.0.0.1"));
    assert_eq!(properties.get("server-port"), Some("25999"));
    assert_eq!(properties.get("enable-rcon"), Some("false"));
    assert_eq!(properties.get("max-tick-time"), Some("-1"));
    assert!(
        std::fs::read_to_string(world_dir.join("eula.txt"))
            .unwrap_or_default()
            .contains("eula=true")
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn damaged_world_folders_are_skipped() {
    let (store, dir) = store("worlds-damaged");
    store.create(&world("Fine"), 1).expect("create");
    std::fs::create_dir_all(dir.join("worlds").join("broken")).expect("dir");
    std::fs::write(dir.join("worlds").join("broken").join(META_FILE), "nope").expect("write");
    std::fs::create_dir_all(dir.join("worlds").join("empty")).expect("dir");
    assert_eq!(store.list().len(), 1);
    assert!(store.get("broken").is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_running_world_cannot_be_deleted_or_renamed() {
    let (store, dir) = store("worlds-running");
    let info = store.create(&world("Busy"), 1).expect("create");
    let path = store.world_dir(&info.id).expect("dir");
    let running = crate::server::ActiveWorld::claim(&path);
    assert!(store.delete(&info.id).is_err());
    assert!(store.rename(&info.id, "Other").is_err());
    assert!(path.is_dir());
    assert_eq!(store.get(&info.id).expect("get").name, "Busy");
    drop(running);
    store.rename(&info.id, "Other").expect("rename");
    store.delete(&info.id).expect("delete");
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(dir);
}
