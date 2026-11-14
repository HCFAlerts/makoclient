use std::fs::{self, File};
use std::io::{BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use sha1::{Digest, Sha1};

const MANIFESTS: [&str; 2] = [
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json",
    "https://launchermeta.mojang.com/mc/game/version_manifest.json",
];
const EULA_URL: &str = "https://aka.ms/MinecraftEULA";

pub struct Running {
    child: Child,
    pub address: String,
}

impl Running {
    pub fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn prepare_and_start(version: &str, directory: &Path, online: bool) -> Result<Running> {
    fs::create_dir_all(directory)?;
    let jar = directory.join("server.jar");
    let download = server_download(version)?;
    ensure_jar(&jar, &download)?;
    let port = free_port()?;
    write_files(directory, port, online)?;
    let java = java8(directory.join("java8"))?;
    let log_path = directory.join("server.log");
    let log = File::create(&log_path).context("Could not create the server log.")?;
    let mut command = Command::new(&java);
    command
        .current_dir(directory)
        .args(["-Xms512M", "-Xmx1024M", "-jar", "server.jar", "nogui"])
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let child = command.spawn().context("Could not start the official server.")?;
    let mut running = Running {
        child,
        address: format!("127.0.0.1:{port}"),
    };
    if let Err(error) = wait_until_ready(&mut running, &log_path) {
        running.stop();
        return Err(error);
    }
    Ok(running)
}

struct Download {
    url: String,
    sha1: String,
}

fn server_download(version: &str) -> Result<Download> {
    let client = http()?;
    let mut manifest = None;
    for url in MANIFESTS {
        if let Ok(response) = client
            .get(url)
            .send()
            .and_then(|response| response.error_for_status())
        {
            manifest = Some(response.text().context("Could not read the version list.")?);
            break;
        }
    }
    let manifest = manifest.context("Could not download the Minecraft version list.")?;
    let version_url = version_url(&manifest, version)
        .with_context(|| format!("Minecraft {version} is not in the official version list."))?;
    let version_json = client
        .get(version_url)
        .send()
        .and_then(|response| response.error_for_status())
        .context("Could not download the version file.")?
        .text()
        .context("Could not read the version file.")?;
    server_from_version(&version_json).context("This Minecraft version has no official server.")
}

fn ensure_jar(path: &Path, download: &Download) -> Result<()> {
    if path.is_file() && file_sha1(path)?.eq_ignore_ascii_case(&download.sha1) {
        return Ok(());
    }
    let client = http()?;
    let bytes = client
        .get(&download.url)
        .send()
        .and_then(|response| response.error_for_status())
        .context("Could not download the official server.")?
        .bytes()
        .context("The official server download stopped.")?;
    let actual = sha1_hex(&bytes);
    if !actual.eq_ignore_ascii_case(&download.sha1) {
        bail!("The official server download did not match Mojang's checksum.");
    }
    let temporary = path.with_extension("jar.part");
    fs::write(&temporary, &bytes)?;
    fs::rename(&temporary, path)?;
    Ok(())
}

fn java8(directory: &Path) -> Result<PathBuf> {
    if let Some(path) = system_java8() {
        return Ok(path);
    }
    fs::create_dir_all(directory)?;
    if let Some(path) = find_java(directory) {
        return Ok(path);
    }
    let archive = directory.join(if cfg!(windows) { "jre.zip" } else { "jre.tar.gz" });
    let client = http()?;
    let url = format!(
        "https://api.adoptium.net/v3/binary/latest/8/ga/{}/{}/jre/hotspot/normal/eclipse?project=jdk",
        java_os(),
        java_arch()
    );
    let mut response = client
        .get(url)
        .send()
        .and_then(|response| response.error_for_status())
        .context("Could not download Java 8. The 1.8.9 server needs it.")?;
    let mut file = File::create(&archive)?;
    let mut bytes = Vec::new();
    response
        .read_to_end(&mut bytes)
        .context("The Java 8 download stopped.")?;
    file.write_all(&bytes)?;
    extract_java(&archive, directory)?;
    find_java(directory).context("Java 8 downloaded, but its java program was not found.")
}

fn system_java8() -> Option<PathBuf> {
    let output = Command::new("java").arg("-version").output().ok()?;
    let text = String::from_utf8_lossy(&output.stderr);
    (java_major(&text) == Some(8)).then(|| PathBuf::from("java"))
}

fn extract_java(archive: &Path, directory: &Path) -> Result<()> {
    if cfg!(windows) {
        let file = File::open(archive)?;
        let mut zip = zip::ZipArchive::new(BufReader::new(file)).context("Java 8 archive is not a zip file.")?;
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index)?;
            let Some(path) = safe_join(directory, entry.name()) else {
                continue;
            };
            if entry.is_dir() {
                fs::create_dir_all(path)?;
                continue;
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut output = File::create(path)?;
            std::io::copy(&mut entry, &mut output)?;
        }
        return Ok(());
    }
    let status = Command::new("tar")
        .args(["-xzf"])
        .arg(archive)
        .arg("-C")
        .arg(directory)
        .status()
        .context("Could not extract Java 8. tar is required.")?;
    if !status.success() {
        bail!("Could not extract Java 8.");
    }
    Ok(())
}

fn find_java(root: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) { "java.exe" } else { "java" };
    let mut stack = vec![root.to_path_buf()];
    let mut seen = 0;
    while let Some(dir) = stack.pop() {
        seen += 1;
        if seen > 4000 {
            break;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().and_then(|n| n.to_str()) == Some(name)
                && path.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()) == Some("bin")
            {
                return Some(path);
            }
        }
    }
    None
}

fn write_files(directory: &Path, port: u16, online: bool) -> Result<()> {
    fs::write(
        directory.join("eula.txt"),
        format!("# Starting singleplayer agrees to the Minecraft EULA: {EULA_URL}\neula=true\n"),
    )?;
    let path = directory.join("server.properties");
    let mut text = if path.is_file() {
        fs::read_to_string(&path).unwrap_or_default()
    } else {
        default_properties()
    };
    text = set_property(&text, "server-port", &port.to_string());
    text = set_property(&text, "online-mode", if online { "true" } else { "false" });
    text = set_property(&text, "spawn-protection", "0");
    fs::write(path, text)?;
    Ok(())
}

fn wait_until_ready(running: &mut Running, log_path: &Path) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(180);
    let mut offset = 0u64;
    while Instant::now() < deadline {
        if let Some(status) = running.child.try_wait()? {
            bail!("The official server stopped before it was ready (exit {status}).");
        }
        if let Ok(mut file) = File::open(log_path) {
            file.seek_read_from(offset)?;
            let mut added = String::new();
            file.read_to_string(&mut added)?;
            offset += added.len() as u64;
            if added.contains("You need to agree to the EULA") {
                bail!("The official server did not accept the Minecraft EULA.");
            }
            if added.contains("Done (") {
                return Ok(());
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    bail!("The official server did not finish starting.");
}

trait SeekRead {
    fn seek_read_from(&mut self, offset: u64) -> Result<()>;
}

impl SeekRead for File {
    fn seek_read_from(&mut self, offset: u64) -> Result<()> {
        use std::io::{Seek, SeekFrom};
        self.seek(SeekFrom::Start(offset))?;
        Ok(())
    }
}

fn free_port() -> Result<u16> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").context("Could not choose a local port.")?;
    Ok(listener.local_addr()?.port())
}

fn http() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()
        .context("Could not start the download client.")
}

fn file_sha1(path: &Path) -> Result<String> {
    let bytes = fs::read(path)?;
    Ok(sha1_hex(&bytes))
}

fn sha1_hex(bytes: &[u8]) -> String {
    Sha1::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn java_os() -> &'static str {
    if cfg!(windows) { "windows" } else { "linux" }
}

fn java_arch() -> &'static str {
    if cfg!(target_arch = "aarch64") { "aarch64" } else { "x64" }
}

pub fn version_url(manifest: &str, version: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(manifest).ok()?;
    json.get("versions")?.as_array()?.iter().find_map(|entry| {
        (entry.get("id")?.as_str()? == version).then(|| entry.get("url")?.as_str()?.to_string())
    })
}

pub fn server_from_version(version_json: &str) -> Option<Download> {
    let json: serde_json::Value = serde_json::from_str(version_json).ok()?;
    let server = json.get("downloads")?.get("server")?;
    Some(Download {
        url: server.get("url")?.as_str()?.to_string(),
        sha1: server.get("sha1")?.as_str()?.to_string(),
    })
}

pub fn java_major(text: &str) -> Option<u32> {
    let marker = text.split("version \"").nth(1)?;
    let version = marker.split('"').next()?;
    if let Some(rest) = version.strip_prefix("1.") {
        return rest.split(['.', '_']).next()?.parse().ok();
    }
    version.split(['.', '_']).next()?.parse().ok()
}

fn default_properties() -> String {
    "motd=Mako singleplayer\nlevel-name=world\ngamemode=0\ndifficulty=1\nmax-players=8\nview-distance=10\nonline-mode=false\nspawn-protection=0\nenable-command-block=false\nsnooper-enabled=false\n".into()
}

pub fn set_property(text: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let prefix = format!("{key}=");
    let mut replaced = false;
    for line in &mut lines {
        if line.trim_start().starts_with(&prefix) {
            *line = format!("{prefix}{value}");
            replaced = true;
        }
    }
    if !replaced {
        lines.push(format!("{prefix}{value}"));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn safe_join(root: &Path, name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    if path.is_absolute() || path.components().any(|part| matches!(part, Component::ParentDir)) {
        return None;
    }
    Some(root.join(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_official_server_from_version_json() {
        let manifest = r#"{"versions":[{"id":"1.8.9","url":"https://example.test/1.8.9.json"},{"id":"1.21.11","url":"https://example.test/new.json"}]}"#;
        assert_eq!(version_url(manifest, "1.8.9").as_deref(), Some("https://example.test/1.8.9.json"));
        assert!(version_url(manifest, "1.7.10").is_none());
        let version = r#"{"downloads":{"server":{"sha1":"abc","url":"https://example.test/server.jar"}}}"#;
        let download = server_from_version(version).unwrap();
        assert_eq!(download.sha1, "abc");
        assert_eq!(download.url, "https://example.test/server.jar");
    }

    #[test]
    fn java8_version_text_is_major_8() {
        assert_eq!(java_major("java version \"1.8.0_432\"\n"), Some(8));
        assert_eq!(java_major("openjdk version \"21.0.2\"\n"), Some(21));
        assert_eq!(java_major("no version"), None);
    }

    #[test]
    fn properties_keep_the_world_and_set_the_port() {
        let text = set_property("level-name=world\nserver-port=25565\n", "server-port", "25570");
        assert!(text.contains("level-name=world"));
        assert!(text.contains("server-port=25570"));
        assert!(!text.contains("server-port=25565"));
        assert!(safe_join(Path::new("java"), "../secret").is_none());
    }
}
