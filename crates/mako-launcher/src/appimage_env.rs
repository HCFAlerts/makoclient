use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

const OWN_VARIABLES: [&str; 2] = ["APPDIR", "APPIMAGE"];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub set: Vec<(OsString, OsString)>,
    pub remove: Vec<OsString>,
}

pub fn plan(vars: impl IntoIterator<Item = (OsString, OsString)>, appdir: &Path) -> Plan {
    let mut plan = Plan::default();
    if appdir.as_os_str().is_empty() {
        return plan;
    }
    for (name, value) in vars {
        if OWN_VARIABLES.iter().any(|own| OsStr::new(own) == name) {
            plan.remove.push(name);
            continue;
        }
        if Path::new(&value).starts_with(appdir) {
            plan.remove.push(name);
            continue;
        }
        let entries: Vec<PathBuf> = std::env::split_paths(&value).collect();
        let kept: Vec<&PathBuf> = entries
            .iter()
            .filter(|entry| !entry.starts_with(appdir))
            .collect();
        if kept.len() == entries.len() {
            continue;
        }
        match std::env::join_paths(kept) {
            Ok(joined) if !joined.is_empty() => plan.set.push((name, joined)),
            _ => plan.remove.push(name),
        }
    }
    plan
}

pub fn clean(command: &mut Command) {
    let Some(appdir) = std::env::var_os("APPDIR").map(PathBuf::from) else {
        return;
    };
    if std::env::var_os("APPIMAGE").is_none() {
        return;
    }
    let plan = plan(std::env::vars_os(), &appdir);
    for name in &plan.remove {
        command.env_remove(name);
    }
    for (name, value) in &plan.set {
        command.env(name, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        pairs
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect()
    }

    const APPDIR: &str = "/tmp/.mount_MakoXYZ";

    #[test]
    fn keeps_only_system_entries_of_a_path_list() {
        let plan = plan(
            vars(&[(
                "LD_LIBRARY_PATH",
                "/tmp/.mount_MakoXYZ/usr/lib:/usr/lib/x86_64-linux-gnu:/tmp/.mount_MakoXYZ/lib:/opt/lib",
            )]),
            Path::new(APPDIR),
        );
        assert_eq!(
            plan.set,
            vec![(
                OsString::from("LD_LIBRARY_PATH"),
                OsString::from("/usr/lib/x86_64-linux-gnu:/opt/lib")
            )]
        );
        assert!(plan.remove.is_empty());
    }

    #[test]
    fn removes_a_variable_that_points_inside_the_appdir() {
        let plan = plan(
            vars(&[(
                "GDK_PIXBUF_MODULE_FILE",
                "/tmp/.mount_MakoXYZ/usr/lib/loaders.cache",
            )]),
            Path::new(APPDIR),
        );
        assert_eq!(plan.remove, vec![OsString::from("GDK_PIXBUF_MODULE_FILE")]);
        assert!(plan.set.is_empty());
    }

    #[test]
    fn keeps_a_variable_outside_the_appdir() {
        let plan = plan(
            vars(&[
                ("HOME", "/home/player"),
                ("PATH", "/usr/bin:/bin"),
                ("LANG", "en_US.UTF-8"),
            ]),
            Path::new(APPDIR),
        );
        assert_eq!(plan, Plan::default());
    }

    #[test]
    fn removes_a_path_list_with_nothing_left() {
        let plan = plan(
            vars(&[(
                "XDG_DATA_DIRS",
                "/tmp/.mount_MakoXYZ/usr/share:/tmp/.mount_MakoXYZ/share",
            )]),
            Path::new(APPDIR),
        );
        assert_eq!(plan.remove, vec![OsString::from("XDG_DATA_DIRS")]);
        assert!(plan.set.is_empty());
    }

    #[test]
    fn does_not_match_a_folder_with_the_same_prefix() {
        let plan = plan(
            vars(&[("MY_PATH", "/tmp/.mount_MakoXYZ2/lib")]),
            Path::new(APPDIR),
        );
        assert_eq!(plan, Plan::default());
    }

    #[test]
    fn removes_the_appimage_markers() {
        let plan = plan(
            vars(&[
                ("APPDIR", APPDIR),
                ("APPIMAGE", "/home/player/MakoClient.AppImage"),
            ]),
            Path::new(APPDIR),
        );
        assert_eq!(
            plan.remove,
            vec![OsString::from("APPDIR"), OsString::from("APPIMAGE")]
        );
    }

    #[test]
    fn changes_nothing_without_an_appdir() {
        let plan = plan(
            vars(&[("LD_LIBRARY_PATH", "/tmp/.mount_MakoXYZ/usr/lib")]),
            Path::new(""),
        );
        assert_eq!(plan, Plan::default());
    }
}
