//! Pure parsing of window titles and JVM command lines, shared by all platform probes.

use std::path::{Path, PathBuf};

use oxeye_core::version::McVersion;
use regex::Regex;

/// `Minecraft 1.16.1` / `Minecraft* 1.16.1`: the second word is the version.
pub fn version_from_window_title(title: &str) -> Option<McVersion> {
    McVersion::from_version_string(title.split(' ').nth(1)?)
}

pub fn is_windows_minecraft_window(title: &str, exe_path: &str) -> bool {
    title.starts_with("Minecraft") && exe_path.contains("javaw.exe")
}

const LIBRARY_PATH_FLAG: &str = "Djava.library.path=";

/// Windows: `jcmd <pid> VM.command_line` output. Finds the natives path in the `jvm_args` line and derives the
/// game directory from it.
pub fn minecraft_dir_from_jcmd(output: &str, is_dir: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    for line in output.lines() {
        if !line.starts_with("jvm_args") {
            continue;
        }
        for arg in line.split(" -") {
            if arg.starts_with(LIBRARY_PATH_FLAG) {
                return minecraft_dir_from_natives_arg(arg.trim(), is_dir);
            }
        }
    }
    None
}

fn minecraft_dir_from_natives_arg(arg: &str, is_dir: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let path = &arg[LIBRARY_PATH_FLAG.len()..];
    if let Some(idx) = path.rfind(".minecraft") {
        return Some(PathBuf::from(&path[..idx + ".minecraft".len()]));
    }
    if arg.ends_with("natives") {
        let dot = PathBuf::from(path.replace("natives", ".minecraft"));
        if is_dir(&dot) {
            return Some(dot);
        }
        let plain = PathBuf::from(path.replace("natives", "minecraft"));
        if is_dir(&plain) {
            return Some(plain);
        }
        return Some(dot);
    }
    None
}

/// macOS/Linux: from the process argv. `--gameDir` (vanilla launcher), else the natives directory's sibling
/// `minecraft`/`.minecraft` (Prism/MultiMC).
pub fn minecraft_dir_from_args(args: &[String], is_dir: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    for pair in args.windows(2) {
        if pair[0] == "--gameDir" {
            return (!pair[1].is_empty()).then(|| PathBuf::from(&pair[1]));
        }
    }
    let prefix = format!("-{LIBRARY_PATH_FLAG}");
    for arg in args {
        if let Some(natives) = arg.strip_prefix(&prefix) {
            let base = natives.strip_suffix("/natives").unwrap_or(natives);
            for sub in ["minecraft", ".minecraft"] {
                let candidate = PathBuf::from(format!("{base}/{sub}"));
                if is_dir(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

pub fn version_from_args(args: &[String]) -> Option<McVersion> {
    let mut version = args.windows(2).find(|pair| pair[0] == "--version").map(|pair| pair[1].clone());
    if let Some(v) = &version {
        let fabric = Regex::new(r"^fabric-loader-\d+\.\d+(?:\.\d+)?-").unwrap();
        version = Some(fabric.replace(v, "").into_owned());
    }
    if version.as_deref().is_none_or(str::is_empty) {
        let client_jar = Regex::new(r"^.*minecraft-([0-9.]+?)-client\.jar$").unwrap();
        let intermediary = Regex::new(r"^.*/intermediary/([0-9.]+)/intermediary/.*$").unwrap();
        version = args.iter().find_map(|arg| {
            client_jar.captures(arg).or_else(|| intermediary.captures(arg)).map(|caps| caps[1].to_owned())
        });
    }
    McVersion::from_version_string(&version?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn title_versions() {
        assert_eq!(version_from_window_title("Minecraft 1.16.1"), Some(McVersion::Pre119));
        assert_eq!(version_from_window_title("Minecraft* 1.20.1 - Singleplayer"), Some(McVersion::Post119));
        assert_eq!(version_from_window_title("Minecraft"), None);
        assert!(is_windows_minecraft_window("Minecraft 1.16", r"C:\java\bin\javaw.exe"));
        assert!(!is_windows_minecraft_window("Minecraft 1.16", r"C:\chrome.exe"));
        assert!(!is_windows_minecraft_window("Notepad", r"C:\java\bin\javaw.exe"));
    }

    #[test]
    fn jcmd_dot_minecraft() {
        let out = "12345:\nVM Arguments:\njvm_args: -Xmx2G -Djava.library.path=C:\\Users\\me\\AppData\\Roaming\\.minecraft\\versions\\1.16.1\\natives -Dfoo=bar\njava_command: net.minecraft.client.main.Main\n";
        assert_eq!(
            minecraft_dir_from_jcmd(out, |_| false),
            Some(PathBuf::from("C:\\Users\\me\\AppData\\Roaming\\.minecraft"))
        );
    }

    #[test]
    fn jcmd_multimc_layout() {
        let out = "jvm_args: -Djava.library.path=C:\\MultiMC\\instances\\RSG\\natives";
        let present = |p: &Path| p == Path::new("C:\\MultiMC\\instances\\RSG\\minecraft");
        assert_eq!(
            minecraft_dir_from_jcmd(out, present),
            Some(PathBuf::from("C:\\MultiMC\\instances\\RSG\\minecraft"))
        );
        // Neither exists: falls back to .minecraft, as the Java code does.
        assert_eq!(
            minecraft_dir_from_jcmd(out, |_| false),
            Some(PathBuf::from("C:\\MultiMC\\instances\\RSG\\.minecraft"))
        );
        assert_eq!(minecraft_dir_from_jcmd("jvm_args: -Xmx1G", |_| true), None);
        assert_eq!(minecraft_dir_from_jcmd("jvm_args: -Djava.library.path=C:\\x\\libs", |_| true), None);
    }

    #[test]
    fn unix_game_dir() {
        let args = s(&["java", "-cp", "x", "Main", "--gameDir", "/home/me/.minecraft", "--version", "1.16.1"]);
        assert_eq!(minecraft_dir_from_args(&args, |_| false), Some(PathBuf::from("/home/me/.minecraft")));
        let prism = s(&["java", "-Djava.library.path=/p/instances/RSG/natives", "Main"]);
        assert_eq!(
            minecraft_dir_from_args(&prism, |p| p == Path::new("/p/instances/RSG/.minecraft")),
            Some(PathBuf::from("/p/instances/RSG/.minecraft"))
        );
        assert_eq!(minecraft_dir_from_args(&prism, |_| false), None);
        assert_eq!(minecraft_dir_from_args(&s(&["java", "--gameDir", ""]), |_| true), None);
    }

    #[test]
    fn unix_versions() {
        assert_eq!(version_from_args(&s(&["--version", "1.16.1"])), Some(McVersion::Pre119));
        assert_eq!(version_from_args(&s(&["--version", "fabric-loader-0.15.7-1.20.4"])), Some(McVersion::Post119));
        assert_eq!(
            version_from_args(&s(&["-cp", "/libs/minecraft-1.16.1-client.jar:/x", "Main"])),
            None,
            "classpath args are not whole-jar paths"
        );
        assert_eq!(version_from_args(&s(&["/libs/net/minecraft-1.18.2-client.jar"])), Some(McVersion::Pre119));
        assert_eq!(
            version_from_args(&s(&["/m/net/fabricmc/intermediary/1.19.2/intermediary/x.jar"])),
            Some(McVersion::Post119)
        );
        assert_eq!(version_from_args(&s(&["java"])), None);
    }
}
