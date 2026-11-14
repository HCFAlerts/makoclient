use super::*;
use crate::testing::temp_dir;

#[test]
fn nothing_is_accepted_until_the_click() {
    let dir = temp_dir("eula");
    let store = EulaStore::new(dir.join("eula-accepted.json"));
    assert!(!store.is_accepted());
    assert!(store.acceptance().is_none());
    let proof = store.accept().expect("accept");
    assert!(store.is_accepted());
    write_eula_file(&dir, &proof).expect("write");
    let text = std::fs::read_to_string(dir.join("eula.txt")).unwrap_or_default();
    assert!(text.lines().any(|line| line == "eula=true"));
    assert!(text.contains(EULA_URL));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_damaged_or_foreign_marker_does_not_count() {
    let dir = temp_dir("eula-bad");
    let path = dir.join("eula-accepted.json");
    let store = EulaStore::new(path.clone());
    std::fs::write(&path, "garbage").expect("write");
    assert!(!store.is_accepted());
    std::fs::write(
        &path,
        "{\"accepted\":false,\"url\":\"https://aka.ms/MinecraftEULA\",\"accepted_at_ms\":1}",
    )
    .expect("write");
    assert!(!store.is_accepted());
    std::fs::write(
        &path,
        "{\"accepted\":true,\"url\":\"https://example.com\",\"accepted_at_ms\":1}",
    )
    .expect("write");
    assert!(!store.is_accepted());
    let _ = std::fs::remove_dir_all(dir);
}
