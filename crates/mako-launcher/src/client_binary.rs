use std::path::{Path, PathBuf};

const V3_SUFFIX: &str = "-v3";

#[cfg(target_arch = "x86_64")]
pub fn cpu_supports_v3() -> bool {
    std::arch::is_x86_feature_detected!("sse3")
        && std::arch::is_x86_feature_detected!("ssse3")
        && std::arch::is_x86_feature_detected!("sse4.1")
        && std::arch::is_x86_feature_detected!("sse4.2")
        && std::arch::is_x86_feature_detected!("popcnt")
        && std::arch::is_x86_feature_detected!("cmpxchg16b")
        && std::arch::is_x86_feature_detected!("avx")
        && std::arch::is_x86_feature_detected!("avx2")
        && std::arch::is_x86_feature_detected!("bmi1")
        && std::arch::is_x86_feature_detected!("bmi2")
        && std::arch::is_x86_feature_detected!("fma")
        && std::arch::is_x86_feature_detected!("f16c")
        && std::arch::is_x86_feature_detected!("lzcnt")
        && std::arch::is_x86_feature_detected!("movbe")
        && std::arch::is_x86_feature_detected!("xsave")
}

#[cfg(not(target_arch = "x86_64"))]
pub fn cpu_supports_v3() -> bool {
    false
}

fn v3_sibling(client: &Path) -> Option<PathBuf> {
    let stem = client.file_stem()?.to_str()?;
    let name = match client.extension().and_then(|extension| extension.to_str()) {
        Some(extension) => format!("{stem}{V3_SUFFIX}.{extension}"),
        None => format!("{stem}{V3_SUFFIX}"),
    };
    Some(client.with_file_name(name))
}

pub fn choose(client: PathBuf, v3_supported: bool) -> PathBuf {
    if !v3_supported {
        return client;
    }
    match v3_sibling(&client) {
        Some(fast) if fast.is_file() => fast,
        _ => client,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder_with(names: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("temp dir");
        for name in names {
            std::fs::write(dir.path().join(name), b"x").expect("write file");
        }
        dir
    }

    #[test]
    fn picks_the_v3_build_when_the_cpu_supports_it() {
        let dir = folder_with(&["mako-client.exe", "mako-client-v3.exe"]);
        let chosen = choose(dir.path().join("mako-client.exe"), true);
        assert_eq!(chosen, dir.path().join("mako-client-v3.exe"));
    }

    #[test]
    fn keeps_the_normal_build_on_an_older_cpu() {
        let dir = folder_with(&["mako-client", "mako-client-v3"]);
        let chosen = choose(dir.path().join("mako-client"), false);
        assert_eq!(chosen, dir.path().join("mako-client"));
    }

    #[test]
    fn keeps_the_normal_build_when_there_is_no_v3_file() {
        let dir = folder_with(&["mako-client"]);
        let chosen = choose(dir.path().join("mako-client"), true);
        assert_eq!(chosen, dir.path().join("mako-client"));
    }

    #[test]
    fn handles_a_name_without_an_extension() {
        assert_eq!(
            v3_sibling(Path::new("/opt/mako-client")),
            Some(PathBuf::from("/opt/mako-client-v3"))
        );
    }
}
