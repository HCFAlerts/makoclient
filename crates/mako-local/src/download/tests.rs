use super::*;
use crate::testing::*;

fn cancel() -> AtomicBool {
    AtomicBool::new(false)
}

fn server(dirs: &Dirs, fetch: &FakeFetch) -> Result<ServerFiles> {
    ensure_server(dirs, fetch, &cancel(), &mut |_| {})
}

fn java(dirs: &Dirs, fetch: &FakeFetch, platform: Option<&str>) -> Result<PathBuf> {
    ensure_java(dirs, fetch, platform, &cancel(), &mut |_| {})
}

#[test]
fn downloads_the_server_once_and_reuses_it_offline() {
    let dirs = Dirs::new(temp_dir("server-ok"));
    let fetch = official_world();
    let files = server(&dirs, &fetch).expect("download");
    assert_eq!(std::fs::read(&files.jar).unwrap_or_default(), JAR);
    assert_eq!(std::fs::read(&files.log_config).unwrap_or_default(), LOG);
    fetch.clear_calls();
    assert_eq!(server(&dirs, &fetch).expect("cached"), files);
    assert!(fetch.calls().is_empty());
    std::fs::write(&files.jar, b"tampered").expect("tamper");
    assert!(verified_server(&dirs).is_none());
    server(&dirs, &fetch).expect("repaired");
    assert_eq!(std::fs::read(&files.jar).unwrap_or_default(), JAR);
    let _ = std::fs::remove_dir_all(dirs.root());
}

#[test]
fn reports_progress_to_the_end() {
    let dirs = Dirs::new(temp_dir("server-progress"));
    let fetch = official_world();
    let mut seen = Vec::new();
    ensure_server(&dirs, &fetch, &cancel(), &mut |p| seen.push(p)).expect("download");
    let last = seen.last().copied().expect("progress");
    assert_eq!(last.phase, Phase::ServerFiles);
    assert_eq!(last.done, last.total);
    assert_eq!(last.total, (JAR.len() + LOG.len()) as u64);
    let _ = std::fs::remove_dir_all(dirs.root());
}

#[test]
fn a_wrong_hash_leaves_no_file_behind() {
    let dirs = Dirs::new(temp_dir("server-bad-hash"));
    let fetch = official_world();
    fetch.put(JAR_URL, b"pretend server jaR");
    assert!(matches!(server(&dirs, &fetch), Err(Error::Checksum { .. })));
    let (jar, _, receipt) = server_paths(&dirs);
    assert!(!jar.exists());
    assert!(!jar.with_file_name("server.jar.part").exists());
    assert!(!receipt.exists());
    let _ = std::fs::remove_dir_all(dirs.root());
}

#[test]
fn a_download_larger_than_announced_is_refused() {
    let dirs = Dirs::new(temp_dir("server-big"));
    let fetch = official_world();
    fetch.put(JAR_URL, b"pretend server jar and then some more");
    assert!(server(&dirs, &fetch).is_err());
    assert!(!server_paths(&dirs).0.exists());
    let _ = std::fs::remove_dir_all(dirs.root());
}

#[test]
fn a_changed_version_description_is_refused() {
    let dirs = Dirs::new(temp_dir("server-details"));
    let fetch = official_world();
    fetch.put(DETAILS_URL, b"{\"downloads\":{}}");
    assert!(matches!(server(&dirs, &fetch), Err(Error::Checksum { .. })));
    let _ = std::fs::remove_dir_all(dirs.root());
}

#[test]
fn only_https_official_hosts_are_followed() {
    for bad in [
        "http://piston-data.mojang.com/server.jar",
        "https://piston-data.mojang.com.evil.example/server.jar",
        "https://evil.example/piston-data.mojang.com/server.jar",
        "https://user@piston-data.mojang.com/server.jar",
        "https://piston-data.mojang.com:8443/server.jar",
        "file:///C:/server.jar",
        "not a url",
    ] {
        let dirs = Dirs::new(temp_dir("server-host"));
        let fetch = official_world();
        publish_version(&fetch, &details_with(bad));
        assert!(
            matches!(server(&dirs, &fetch), Err(Error::UntrustedUrl(_))),
            "{bad}"
        );
        assert!(!fetch.calls().iter().any(|call| call == bad));
        let _ = std::fs::remove_dir_all(dirs.root());
    }
    assert!(official("https://piston-meta.mojang.com/a").is_ok());
    assert!(official("https://launchermeta.mojang.com/a").is_ok());
}

#[test]
fn a_missing_logging_configuration_stops_the_download() {
    let dirs = Dirs::new(temp_dir("server-nolog"));
    let fetch = official_world();
    let details = format!(
        "{{\"id\":\"1.8.9\",\"downloads\":{{\"server\":{}}}}}",
        artifact(JAR_URL, JAR)
    );
    publish_version(&fetch, &details);
    assert!(matches!(server(&dirs, &fetch), Err(Error::Manifest(_))));
    let _ = std::fs::remove_dir_all(dirs.root());
}

#[test]
fn installs_the_java_runtime_and_repairs_one_bad_file() {
    let dirs = Dirs::new(temp_dir("java-ok"));
    let fetch = FakeFetch::default();
    with_runtime(&fetch, "");
    let exe = java(&dirs, &fetch, Some(PLATFORM)).expect("install");
    assert!(exe.is_file());
    assert_eq!(exe, java_executable(&dirs));
    fetch.clear_calls();
    assert_eq!(java(&dirs, &fetch, Some(PLATFORM)).expect("cached"), exe);
    assert!(fetch.calls().is_empty());
    std::fs::write(runtime_root(&dirs).join("lib/rt.jar"), b"broken").expect("tamper");
    assert!(verified_java(&dirs, PLATFORM).is_none());
    fetch.clear_calls();
    java(&dirs, &fetch, Some(PLATFORM)).expect("repair");
    let calls = fetch.calls();
    assert!(calls.iter().any(|call| call.ends_with("lib_rt.jar")));
    assert!(!calls.contains(&runtime_url(java_name())));
    assert!(verified_java(&dirs, PLATFORM).is_some());
    let _ = std::fs::remove_dir_all(dirs.root());
}

#[test]
fn the_runtime_is_not_trusted_for_another_platform() {
    let dirs = Dirs::new(temp_dir("java-platform"));
    let fetch = FakeFetch::default();
    with_runtime(&fetch, "");
    java(&dirs, &fetch, Some(PLATFORM)).expect("install");
    assert!(verified_java(&dirs, "linux").is_none());
    assert!(matches!(
        java(&dirs, &fetch, Some("linux")),
        Err(Error::UnsupportedPlatform)
    ));
    assert!(matches!(
        java(&dirs, &fetch, None),
        Err(Error::UnsupportedPlatform)
    ));
    let _ = std::fs::remove_dir_all(dirs.root());
}

#[test]
fn runtime_paths_and_links_cannot_escape() {
    for entry in [
        "\"../evil.txt\":{\"type\":\"directory\"}",
        "\"/abs\":{\"type\":\"directory\"}",
        "\"C:/evil\":{\"type\":\"directory\"}",
        "\"a\\\\b\":{\"type\":\"directory\"}",
        "\"lib/link\":{\"type\":\"link\",\"target\":\"../../outside\"}",
        "\"lib/link\":{\"type\":\"link\",\"target\":\"/etc/passwd\"}",
    ] {
        let dirs = Dirs::new(temp_dir("java-escape"));
        let fetch = FakeFetch::default();
        with_runtime(&fetch, entry);
        assert!(
            matches!(java(&dirs, &fetch, Some(PLATFORM)), Err(Error::Manifest(_))),
            "{entry}"
        );
        let _ = std::fs::remove_dir_all(dirs.root());
    }
    assert!(safe_link_target(Path::new("lib/link"), "rt.jar").is_some());
    assert!(safe_link_target(Path::new("lib/link"), "../bin/java").is_some());
    assert!(safe_link_target(Path::new("link"), "../x").is_none());
}

#[test]
fn a_runtime_file_with_a_wrong_hash_stops_the_install() {
    let dirs = Dirs::new(temp_dir("java-hash"));
    let fetch = FakeFetch::default();
    with_runtime(&fetch, "");
    fetch.put(&runtime_url("lib/rt.jar"), b"pretend class libraRy");
    assert!(matches!(
        java(&dirs, &fetch, Some(PLATFORM)),
        Err(Error::Checksum { .. })
    ));
    assert!(!runtime_receipt_path(&dirs).exists());
    let _ = std::fs::remove_dir_all(dirs.root());
}

#[test]
fn a_runtime_manifest_with_a_wrong_hash_is_refused() {
    let dirs = Dirs::new(temp_dir("java-manifest"));
    let fetch = FakeFetch::default();
    with_runtime(&fetch, "");
    fetch.put(RUNTIME_URL, b"{\"files\":{}}");
    assert!(matches!(
        java(&dirs, &fetch, Some(PLATFORM)),
        Err(Error::Checksum { .. })
    ));
    let _ = std::fs::remove_dir_all(dirs.root());
}

#[test]
fn cancelling_stops_the_install() {
    let dirs = Dirs::new(temp_dir("java-cancel"));
    let fetch = FakeFetch::default();
    with_runtime(&fetch, "");
    let stop = AtomicBool::new(true);
    let result = ensure_java(&dirs, &fetch, Some(PLATFORM), &stop, &mut |_| {});
    assert!(matches!(result, Err(Error::Cancelled)));
    let _ = std::fs::remove_dir_all(dirs.root());
}
