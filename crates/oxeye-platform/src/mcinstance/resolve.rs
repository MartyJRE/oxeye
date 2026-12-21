//! Pure parsing of window titles and JVM command lines, shared by all platform probes.

use std::path::{Path, PathBuf};

use oxeye_core::version::McVersion;
use regex::Regex;

/// `Minecraft 1.16.1` / `Minecraft* 1.16.1`: the second word is the version.
pub fn version_from_window_title(title: &str) -> Option<McVersion> {
    McVersion::from_version_string(title.split(' ').nth(1)?)
}

/// `javaw.exe`, or `java.exe` when a launcher such as Prism shows the console window.
pub fn is_windows_minecraft_window(title: &str, exe_path: &str) -> bool {
    let exe_name = exe_path.rsplit(['\\', '/']).next().unwrap_or(exe_path).to_ascii_lowercase();
    title.starts_with("Minecraft") && matches!(exe_name.as_str(), "javaw.exe" | "java.exe")
}

const LIBRARY_PATH_FLAG: &str = "Djava.library.path=";

/// Windows: `jcmd <pid> VM.command_line` output. Finds the natives path in the `jvm_args` line and derives the
/// game directory from it.
pub fn minecraft_dir_from_jcmd(output: &str, is_dir: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    for line in output.lines() {
        if !line.starts_with("jvm_args") {
            continue;
        }
        let flag = format!("-{LIBRARY_PATH_FLAG}");
        let Some(start) = line.find(&flag) else { continue };
        return minecraft_dir_from_natives_arg(library_path_argument(&line[start + 1..]), is_dir);
    }
    None
}

/// The `java.library.path=...` argument at the start of `rest`. It ends where the next JVM option starts, not at
/// the next " -": instance names such as `RSG - 1.16.1` contain it.
fn library_path_argument(rest: &str) -> &str {
    const NEXT_OPTION_PREFIXES: [&str; 6] = [" -D", " -X", " -cp ", " -classpath ", " -jar ", " --"];
    let end = NEXT_OPTION_PREFIXES.iter().filter_map(|prefix| rest.find(prefix)).min().unwrap_or(rest.len());
    rest[..end].trim()
}

/// Splits a Windows command line like `CommandLineToArgvW`.
pub fn split_windows_command_line(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut chars = line.chars().peekable();
    loop {
        while chars.next_if(|c| matches!(c, ' ' | '\t')).is_some() {}
        if chars.peek().is_none() {
            return args;
        }
        let (mut arg, mut quoted) = (String::new(), false);
        loop {
            let mut backslashes = 0;
            while chars.next_if_eq(&'\\').is_some() {
                backslashes += 1;
            }
            // Backslashes only escape when they precede a quote; paths keep theirs.
            if chars.peek() == Some(&'"') {
                arg.extend(std::iter::repeat_n('\\', backslashes / 2));
                chars.next();
                if backslashes % 2 == 1 {
                    arg.push('"');
                } else {
                    quoted = !quoted;
                }
                continue;
            }
            arg.extend(std::iter::repeat_n('\\', backslashes));
            match chars.peek() {
                None => break,
                Some(' ' | '\t') if !quoted => break,
                Some(_) => arg.extend(chars.next()),
            }
        }
        args.push(arg);
    }
}

/// Windows: from the process command line. `--gameDir` (vanilla launcher), else the natives directory
/// (Prism, MultiMC and MCSR Launcher pass the game arguments over stdin).
pub fn minecraft_dir_from_windows_args(args: &[String], is_dir: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let game_dir = args.windows(2).find(|pair| pair[0] == "--gameDir").map(|pair| pair[1].as_str());
    if let Some(dir) = game_dir.filter(|dir| is_dir(Path::new(dir))) {
        return Some(PathBuf::from(dir));
    }
    minecraft_dir_from_natives_arg(windows_library_path(args)?.trim_end_matches(['/', '\\']), is_dir)
}

/// The `java.library.path=...` argument, without its leading dash.
pub fn windows_library_path(args: &[String]) -> Option<&str> {
    args.iter().find_map(|arg| arg.strip_prefix('-').filter(|arg| arg.starts_with(LIBRARY_PATH_FLAG)))
}

fn minecraft_dir_from_natives_arg(arg: &str, is_dir: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let path = &arg[LIBRARY_PATH_FLAG.len()..];
    if let Some(idx) = path.rfind(".minecraft") {
        return Some(PathBuf::from(&path[..idx + ".minecraft".len()]));
    }
    if let Some(parent) = path.strip_suffix("natives") {
        let dot = PathBuf::from(format!("{parent}.minecraft"));
        if is_dir(&dot) {
            return Some(dot);
        }
        let plain = PathBuf::from(format!("{parent}minecraft"));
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

    #[test]
    fn windows_command_lines_split_like_the_shell_does() {
        let line = r#""C:\Program Files\Java\bin\javaw.exe" -Xmx2G "-Djava.library.path=C:/Users/Jan Novák/Prism/instances/RSG - 1.16.1/natives" -Dq=a\"b "C:\dir\\" last"#;
        assert_eq!(
            split_windows_command_line(line),
            [
                r"C:\Program Files\Java\bin\javaw.exe",
                "-Xmx2G",
                "-Djava.library.path=C:/Users/Jan Novák/Prism/instances/RSG - 1.16.1/natives",
                r#"-Dq=a"b"#,
                r"C:\dir\",
                "last",
            ]
        );
        assert!(split_windows_command_line("  ").is_empty());
    }

    #[test]
    fn windows_args_find_the_game_directory_of_each_launcher() {
        let args = |line: &str| split_windows_command_line(line);
        let prism = args(r#"javaw.exe "-Djava.library.path=C:/Prism/instances/MCSR Ranked/natives" -cp x Entry"#);
        let find =
            |args: &[String], existing: &str| minecraft_dir_from_windows_args(args, |dir| dir == Path::new(existing));
        assert_eq!(
            find(&prism, "C:/Prism/instances/MCSR Ranked/minecraft"),
            Some("C:/Prism/instances/MCSR Ranked/minecraft".into())
        );
        assert_eq!(
            find(&prism, "C:/Prism/instances/MCSR Ranked/.minecraft"),
            Some("C:/Prism/instances/MCSR Ranked/.minecraft".into())
        );
        let vanilla =
            args(r"javaw.exe -Djava.library.path=C:\mc\.minecraft\bin\abc Main --gameDir D:\runs --accessToken x");
        assert_eq!(find(&vanilla, r"D:\runs"), Some(r"D:\runs".into()));
        assert_eq!(find(&vanilla, ""), Some(r"C:\mc\.minecraft".into()), "a missing gameDir falls back to the natives");
        assert_eq!(find(&args("javaw.exe @args.txt"), ""), None);
    }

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
    fn jcmd_instance_names_may_contain_a_dash() {
        let out = "jvm_args: -Xmx2G -Djava.library.path=D:\\Prism\\instances\\RSG - 1.16.1\\natives -Dfoo=bar";
        let present = |p: &Path| p == Path::new("D:\\Prism\\instances\\RSG - 1.16.1\\minecraft");
        assert_eq!(
            minecraft_dir_from_jcmd(out, present),
            Some(PathBuf::from("D:\\Prism\\instances\\RSG - 1.16.1\\minecraft"))
        );
        let last = "jvm_args: -Djava.library.path=D:\\Prism\\instances\\A - B\\natives";
        assert_eq!(
            minecraft_dir_from_jcmd(last, |_| false),
            Some(PathBuf::from("D:\\Prism\\instances\\A - B\\.minecraft"))
        );
    }

    #[test]
    fn the_console_java_exe_counts_as_minecraft() {
        assert!(is_windows_minecraft_window("Minecraft* 1.16.1", r"C:\Program Files\Java\bin\java.exe"));
        assert!(is_windows_minecraft_window("Minecraft 1.16.1", r"C:\jdk\bin\JAVAW.EXE"));
        assert!(!is_windows_minecraft_window("Minecraft 1.16.1", r"C:\jdk\bin\notjava.exe"));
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
    fn jcmd_only_the_last_natives_component_is_replaced() {
        let out = "jvm_args: -Djava.library.path=D:\\natives-test\\instances\\RSG\\natives -Xmx1G";
        let present = |p: &Path| p == Path::new("D:\\natives-test\\instances\\RSG\\minecraft");
        assert_eq!(
            minecraft_dir_from_jcmd(out, present),
            Some(PathBuf::from("D:\\natives-test\\instances\\RSG\\minecraft"))
        );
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
