use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use mako_protocol::packet::Packet;
use mako_protocol::play::{
    clientbound::ResourcePackSend,
    serverbound::{ResourcePackResult, ResourcePackStatus},
};

#[test]
#[ignore = "requires the vanilla 1.8.9 client and libraries in MAKO_MINECRAFT_DIR"]
fn resource_pack_packets_match_vanilla() -> Result<(), Box<dyn std::error::Error>> {
    let root =
        PathBuf::from(std::env::var_os("MAKO_MINECRAFT_DIR").ok_or("set MAKO_MINECRAFT_DIR")?);
    let classpath = std::env::join_paths([
        root.join("versions/1.8.9/1.8.9.jar"),
        root.join("libraries/io/netty/netty-all/4.0.23.Final/netty-all-4.0.23.Final.jar"),
        root.join("libraries/com/google/guava/guava/17.0/guava-17.0.jar"),
    ])?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/PackWireOracle.java");
    let request = ResourcePackSend {
        url: "https://example.test/pack.zip".into(),
        hash: "0123456789abcdef0123456789abcdef01234567".into(),
    };
    let output = Command::new("java")
        .arg("--class-path")
        .arg(classpath)
        .arg(source)
        .args([&request.url, &request.hash])
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut expected = vec![request.encode()?];
    for status in [
        ResourcePackResult::SuccessfullyLoaded,
        ResourcePackResult::Declined,
        ResourcePackResult::FailedDownload,
        ResourcePackResult::Accepted,
    ] {
        expected.push(
            ResourcePackStatus {
                hash: request.hash.clone(),
                status,
            }
            .encode()?,
        );
    }
    let actual = String::from_utf8(output.stdout)?;
    let actual: Vec<_> = actual.lines().collect();
    assert_eq!(actual.len(), expected.len());
    for (wire, expected) in actual.into_iter().zip(expected) {
        let mut hex = String::new();
        for byte in expected {
            write!(hex, "{byte:02x}")?;
        }
        assert_eq!(wire, &hex[2..]);
    }
    Ok(())
}
