use std::path::{Path, PathBuf};
use std::process::Command;

use mako_protocol::client::{BRAND, BRAND_CHANNEL, brand_message};
use mako_protocol::packet::Packet;

#[test]
#[ignore = "requires the vanilla 1.8.9 client and libraries in MAKO_MINECRAFT_DIR"]
fn client_brand_matches_vanilla() -> Result<(), Box<dyn std::error::Error>> {
    let root =
        PathBuf::from(std::env::var_os("MAKO_MINECRAFT_DIR").ok_or("set MAKO_MINECRAFT_DIR")?);
    let jar = root.join("versions/1.8.9/1.8.9.jar");
    let classpath = std::env::join_paths([
        jar.clone(),
        root.join("libraries/io/netty/netty-all/4.0.23.Final/netty-all-4.0.23.Final.jar"),
        root.join("libraries/com/google/guava/guava/17.0/guava-17.0.jar"),
    ])?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/PluginWireOracle.java");
    let output = Command::new("java")
        .arg("--class-path")
        .arg(classpath)
        .arg(source)
        .arg(jar)
        .arg(BRAND_CHANNEL)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout)?;
    let mut lines = stdout.lines();
    assert_eq!(lines.next(), Some(BRAND));
    let ours: String = brand_message()?
        .encode()?
        .iter()
        .skip(1)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let wires: Vec<_> = lines.collect();
    assert!(!wires.is_empty());
    for wire in wires {
        assert_eq!(wire, ours);
    }
    Ok(())
}
