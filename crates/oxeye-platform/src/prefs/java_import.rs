//! Read-only readers for Java's `Preferences.userNodeForPackage(Main.class)`, i.e. the node `/ninjabrainbot`.
//! Nothing here ever writes to the Java store.

use std::collections::BTreeMap;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::path::PathBuf;

pub const JAVA_NODE: &str = "ninjabrainbot";

/// Reads the Java store for the current OS. `None` if it does not exist or can't be read.
pub fn read_java_prefs() -> Option<BTreeMap<String, String>> {
    #[cfg(target_os = "macos")]
    {
        let path = home_dir()?.join("Library/Preferences/com.apple.java.util.prefs.plist");
        parse_macos_plist(&std::fs::read(path).ok()?)
    }
    #[cfg(target_os = "linux")]
    {
        let path = home_dir()?.join(".java/.userPrefs").join(JAVA_NODE).join("prefs.xml");
        parse_linux_prefs_xml(&std::fs::read_to_string(path).ok()?)
    }
    #[cfg(windows)]
    {
        let mut command = std::process::Command::new("reg");
        let output = {
            use std::os::windows::process::CommandExt;
            command
                .args(["query", &format!(r"HKCU\Software\JavaSoft\Prefs\{JAVA_NODE}")])
                .creation_flags(0x0800_0000)
                .output()
                .ok()?
        };
        if !output.status.success() {
            return None;
        }
        Some(parse_windows_reg_query(&String::from_utf8_lossy(&output.stdout)))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        None
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn home_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|d| d.home_dir().to_path_buf())
}

/// The macOS store is one plist for all Java apps: the root node is the dictionary under `/`, and each child node
/// is a dictionary under `<name>/` inside its parent.
pub fn parse_macos_plist(bytes: &[u8]) -> Option<BTreeMap<String, String>> {
    let root = plist::Value::from_reader(std::io::Cursor::new(bytes)).ok()?;
    let root = root.as_dictionary()?;
    let nested = root.get("/").and_then(|v| v.as_dictionary()).and_then(|d| d.get(&format!("{JAVA_NODE}/")));
    let node = nested
        .or_else(|| {
            [format!("/{JAVA_NODE}/"), format!("/{JAVA_NODE}"), JAVA_NODE.to_owned()]
                .iter()
                .find_map(|key| root.get(key))
        })?
        .as_dictionary()?;
    Some(
        node.iter()
            .filter_map(|(key, value)| {
                let text = match value {
                    plist::Value::String(s) => s.clone(),
                    plist::Value::Boolean(b) => b.to_string(),
                    plist::Value::Integer(i) => i.to_string(),
                    plist::Value::Real(r) => r.to_string(),
                    _ => return None,
                };
                Some((key.clone(), text))
            })
            .collect(),
    )
}

/// `prefs.xml` as written by `FileSystemPreferences`: `<entry key="..." value="..."/>` elements.
pub fn parse_linux_prefs_xml(xml: &str) -> Option<BTreeMap<String, String>> {
    if !xml.contains("<map") {
        return None;
    }
    let mut out = BTreeMap::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<entry") {
        let after = &rest[start + "<entry".len()..];
        let end = after.find('>')?;
        let tag = &after[..end];
        if let (Some(key), Some(value)) = (xml_attr(tag, "key"), xml_attr(tag, "value")) {
            out.insert(key, value);
        }
        rest = &after[end..];
    }
    Some(out)
}

fn xml_attr(tag: &str, name: &str) -> Option<String> {
    let mut search = tag;
    loop {
        let idx = search.find(name)?;
        let before_ok = idx == 0 || search[..idx].ends_with(char::is_whitespace);
        let after = search[idx + name.len()..].trim_start();
        if before_ok {
            if let Some(after_eq) = after.strip_prefix('=') {
                let after_eq = after_eq.trim_start();
                let quote = after_eq.chars().next().filter(|c| *c == '"' || *c == '\'')?;
                let body = &after_eq[1..];
                let close = body.find(quote)?;
                return Some(xml_unescape(&body[..close]));
            }
        }
        search = &search[idx + name.len()..];
    }
}

fn xml_unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let tail = &rest[amp..];
        let Some(semi) = tail.find(';') else {
            out.push_str(tail);
            return out;
        };
        let entity = &tail[1..semi];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => out.push(c),
            None => out.push_str(&tail[..=semi]),
        }
        rest = &tail[semi + 1..];
    }
    out.push_str(rest);
    out
}

/// Output of `reg query HKCU\Software\JavaSoft\Prefs\ninjabrainbot`. Value names are Java-escaped
/// (see [`unescape_windows_name`]); only `REG_SZ` values exist since Java stores every type as a string.
pub fn parse_windows_reg_query(output: &str) -> BTreeMap<String, String> {
    const SEP: &str = "    REG_SZ    ";
    let mut out = BTreeMap::new();
    for line in output.lines() {
        if !line.starts_with(char::is_whitespace) {
            continue;
        }
        let line = line.trim_start();
        if let Some((name, value)) = line.split_once(SEP) {
            out.insert(unescape_windows_name(name), value.to_owned());
        } else if let Some(name) = line.strip_suffix("    REG_SZ") {
            out.insert(unescape_windows_name(name), String::new());
        }
    }
    out
}

/// Inverse of `WindowsPreferences.toWindowsName`: `/x` is an uppercase `X`, `//` is a backslash and a
/// lone `\` is a slash. So the key `autoReset` is stored as `auto/reset`.
pub fn unescape_windows_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars();
    while let Some(c) = chars.next() {
        match c {
            '/' => match chars.next() {
                Some('/') => out.push('\\'),
                Some(next) => out.extend(next.to_uppercase()),
                None => out.push('/'),
            },
            '\\' => out.push('/'),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plist_xml_fixture() {
        let plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>/other/</key><dict><key>autoReset</key><string>no</string></dict>
<key>/ninjabrainbot/</key><dict>
<key>autoReset</key><string>true</string>
<key>fov</key><string>30.0</string>
<key>hotkey</key><string>29,56</string>
</dict></dict></plist>"#;
        let map = parse_macos_plist(plist.as_bytes()).unwrap();
        assert_eq!(map.len(), 3);
        assert_eq!(map["autoReset"], "true");
        assert_eq!(map["hotkey"], "29,56");
    }

    #[test]
    fn plist_as_java_writes_it_nests_nodes_under_the_root_node() {
        let plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>/</key><dict>
<key>com/</key><dict><key>apple/</key><dict><key>autoReset</key><string>no</string></dict></dict>
<key>ninjabrainbot/</key><dict>
<key>settings_version</key><string>3</string>
<key>window_x</key><string>100</string>
<key>child/</key><dict><key>window_x</key><string>7</string></dict>
</dict>
</dict></dict></plist>"#;
        let map = parse_macos_plist(plist.as_bytes()).unwrap();
        assert_eq!(map.len(), 2);
        assert_eq!(map["settings_version"], "3");
        assert_eq!(map["window_x"], "100");
    }

    #[test]
    fn plist_without_our_node() {
        let plist = br#"<?xml version="1.0"?><plist version="1.0"><dict><key>/x/</key><dict/></dict></plist>"#;
        assert_eq!(parse_macos_plist(plist), None);
        assert_eq!(parse_macos_plist(b"not a plist"), None);
    }

    #[test]
    fn linux_xml_fixture() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<!DOCTYPE map SYSTEM "http://java.sun.com/dtd/preferences.dtd">
<map MAP_XML_VERSION="1.0">
  <entry key="autoReset" value="true"/>
  <entry key="name" value="a &amp; b &lt;c&gt; &#233;"/>
  <entry value="x" key="empty-value-first"/>
</map>"#;
        let map = parse_linux_prefs_xml(xml).unwrap();
        assert_eq!(map["autoReset"], "true");
        assert_eq!(map["name"], "a & b <c> \u{e9}");
        assert_eq!(map["empty-value-first"], "x");
        assert_eq!(parse_linux_prefs_xml("garbage"), None);
    }

    #[test]
    fn windows_reg_fixture() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\JavaSoft\\Prefs\\ninjabrainbot\r\n    auto/reset/timer    REG_SZ    true\r\n    fov    REG_SZ    30.0\r\n    empty    REG_SZ    \r\n\r\nHKEY_CURRENT_USER\\Software\\JavaSoft\\Prefs\\ninjabrainbot\\sub\r\n";
        let map = parse_windows_reg_query(out);
        assert_eq!(map.len(), 3);
        assert_eq!(map["autoResetTimer"], "true");
        assert_eq!(map["fov"], "30.0");
        assert_eq!(map["empty"], "");
    }

    #[test]
    fn windows_name_escaping() {
        assert_eq!(unescape_windows_name("a/bc/d"), "aBcD");
        assert_eq!(unescape_windows_name("a//b"), "a\\b");
        assert_eq!(unescape_windows_name("a\\b"), "a/b");
    }
}
