//! Port of `io/updatechecker/`: asks the GitHub releases API whether a newer stable release exists.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

pub const DEFAULT_OWNER: &str = "MartyJRE";
pub const DEFAULT_REPO: &str = "oxeye";

/// `VersionURL`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionUrl {
    pub url: String,
    pub html_url: String,
    pub tag: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateCheckerConfig {
    pub owner: String,
    pub repo: String,
    pub api_base: String,
    /// The release asset to link to: the file name suffix of this OS's installer (see `release.yml`).
    pub asset_suffix: String,
}

/// Suffix of the release asset users download on this OS.
pub const fn default_asset_suffix() -> &'static str {
    if cfg!(target_os = "macos") {
        ".dmg"
    } else if cfg!(target_os = "windows") {
        "-setup.exe"
    } else {
        ".AppImage"
    }
}

impl Default for UpdateCheckerConfig {
    fn default() -> Self {
        Self {
            owner: DEFAULT_OWNER.to_owned(),
            repo: DEFAULT_REPO.to_owned(),
            api_base: "https://api.github.com".to_owned(),
            asset_suffix: default_asset_suffix().to_owned(),
        }
    }
}

impl UpdateCheckerConfig {
    pub fn releases_url(&self) -> String {
        format!("{}/repos/{}/{}/releases", self.api_base, self.owner, self.repo)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    Http(String),
    Json(String),
    MissingField(&'static str),
    InvalidTimestamp(String),
    NoStableRelease,
    NoMatchingAsset,
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UpdateError::Http(e) => write!(f, "request failed: {e}"),
            UpdateError::Json(e) => write!(f, "invalid JSON: {e}"),
            UpdateError::MissingField(name) => write!(f, "missing or mistyped field '{name}'"),
            UpdateError::InvalidTimestamp(t) => write!(f, "invalid timestamp '{t}'"),
            UpdateError::NoStableRelease => f.write_str("no stable release found"),
            UpdateError::NoMatchingAsset => f.write_str("No jar file found in latest release"),
        }
    }
}

impl std::error::Error for UpdateError {}

/// Where the releases JSON comes from; faked in tests.
pub trait ReleaseSource {
    fn fetch(&self, url: &str) -> Result<String, UpdateError>;
}

pub struct HttpReleaseSource;

impl ReleaseSource for HttpReleaseSource {
    fn fetch(&self, url: &str) -> Result<String, UpdateError> {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent("ninjabrain-bot-update-checker")
            .build();
        agent
            .get(url)
            .set("accept", "application/vnd.github.v3+json")
            .call()
            .map_err(|e| UpdateError::Http(e.to_string()))?
            .into_string()
            .map_err(|e| UpdateError::Http(e.to_string()))
    }
}

/// `GithubUpdateChecker.checkForUpdates`: `Ok(None)` when the running version is current.
pub fn check_for_updates(
    source: &dyn ReleaseSource,
    config: &UpdateCheckerConfig,
    current_version: &str,
) -> Result<Option<VersionUrl>, UpdateError> {
    let body = source.fetch(&config.releases_url())?;
    let releases: Value = serde_json::from_str(&body).map_err(|e| UpdateError::Json(e.to_string()))?;
    let releases = releases.as_array().ok_or_else(|| UpdateError::Json("expected an array of releases".to_owned()))?;
    let latest = latest_release(releases)?.ok_or(UpdateError::NoStableRelease)?;
    let tag = string_field(latest, "tag_name")?;
    let assets = latest.get("assets").and_then(Value::as_array).ok_or(UpdateError::MissingField("assets"))?;
    let order = compare_versions(semantic_version(tag).as_deref(), semantic_version(current_version).as_deref());
    // Java ignores pre-release suffixes; a pre-release build is older than the stable release of its version.
    if order == 1 || (order == 0 && is_prerelease(current_version) && !is_prerelease(tag)) {
        return Ok(Some(VersionUrl {
            url: https_url(download_url(assets, &config.asset_suffix)?, "browser_download_url")?,
            html_url: https_url(string_field(latest, "html_url")?.to_owned(), "html_url")?,
            tag: tag.to_owned(),
        }));
    }
    Ok(None)
}

/// The app opens these links, so anything but a web address is refused.
fn https_url(url: String, name: &'static str) -> Result<String, UpdateError> {
    if url.starts_with("https://") {
        Ok(url)
    } else {
        Err(UpdateError::MissingField(name))
    }
}

fn string_field<'a>(object: &'a Value, name: &'static str) -> Result<&'a str, UpdateError> {
    object.get(name).and_then(Value::as_str).ok_or(UpdateError::MissingField(name))
}

/// The non-prerelease with the latest `published_at`; the first one wins a tie.
fn latest_release(releases: &[Value]) -> Result<Option<&Value>, UpdateError> {
    let mut latest = None;
    let mut latest_time = parse_instant("2007-12-03T10:15:30.00Z").expect("constant");
    for release in releases {
        if release.get("prerelease").and_then(Value::as_bool).ok_or(UpdateError::MissingField("prerelease"))? {
            continue;
        }
        let published = string_field(release, "published_at")?;
        let time = parse_instant(published).ok_or_else(|| UpdateError::InvalidTimestamp(published.to_owned()))?;
        if time > latest_time {
            latest_time = time;
            latest = Some(release);
        }
    }
    Ok(latest)
}

fn download_url(assets: &[Value], suffix: &str) -> Result<String, UpdateError> {
    for asset in assets {
        if string_field(asset, "name")?.ends_with(suffix) {
            return Ok(string_field(asset, "browser_download_url")?.to_owned());
        }
    }
    Err(UpdateError::NoMatchingAsset)
}

/// First `\d+\.\d+\.\d+` in the text as integers. `None` if there is none or a part overflows `i32`
/// (Java's `Integer.parseInt` fails there and the checker treats it as no version).
pub fn semantic_version(s: &str) -> Option<Vec<i32>> {
    version_match(s)?.0.iter().map(|p| p.parse::<i32>().ok()).collect()
}

/// Whether the version carries a pre-release suffix, as in `0.1.0-alpha.1`.
pub fn is_prerelease(s: &str) -> bool {
    version_match(s).is_some_and(|(_, end)| s.as_bytes().get(end) == Some(&b'-'))
}

/// The parts of the first `\d+\.\d+\.\d+` and where it ends.
fn version_match(s: &str) -> Option<(Vec<&str>, usize)> {
    let bytes = s.as_bytes();
    let digits_from = |start: usize| bytes[start..].iter().take_while(|b| b.is_ascii_digit()).count();
    for start in 0..bytes.len() {
        if !bytes[start].is_ascii_digit() {
            continue;
        }
        let mut pos = start;
        let mut parts = Vec::new();
        for i in 0..3 {
            let n = digits_from(pos);
            if n == 0 {
                break;
            }
            parts.push(&s[pos..pos + n]);
            pos += n;
            if i < 2 {
                if bytes.get(pos) != Some(&b'.') {
                    break;
                }
                pos += 1;
            }
        }
        if parts.len() == 3 {
            return Some((parts, pos));
        }
    }
    None
}

/// 1 if `a` is newer than `b`, -1 if older, 0 if equivalent. Missing parts count as 0; no version sorts lowest.
pub fn compare_versions(a: Option<&[i32]>, b: Option<&[i32]>) -> i32 {
    let (a, b) = match (a, b) {
        (None, None) => return 0,
        (_, None) => return 1,
        (None, _) => return -1,
        (Some(a), Some(b)) => (a, b),
    };
    for i in 0..a.len().max(b.len()) {
        let va = a.get(i).copied().unwrap_or(0);
        let vb = b.get(i).copied().unwrap_or(0);
        if va > vb {
            return 1;
        }
        if vb > va {
            return -1;
        }
    }
    0
}

/// `Instant.parse` as `(epoch seconds, nanos)`. Accepts `Z` and `+hh:mm` offsets, optional fraction.
pub fn parse_instant(s: &str) -> Option<(i64, u32)> {
    let b = s.as_bytes();
    let num = |from: usize, len: usize| -> Option<i64> {
        let part = s.get(from..from + len)?;
        part.bytes().all(|c| c.is_ascii_digit()).then(|| part.parse().ok()).flatten()
    };
    let expect = |i: usize, c: u8| (b.get(i) == Some(&c)).then_some(());
    let (year, month, day) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    expect(4, b'-')?;
    expect(7, b'-')?;
    expect(10, b'T')?;
    let (hour, minute, mut second) = (num(11, 2)?, num(14, 2)?, num(17, 2)?);
    expect(13, b':')?;
    expect(16, b':')?;
    let mut pos = 19;
    let mut nanos: u32 = 0;
    if b.get(pos) == Some(&b'.') {
        let digits = b[pos + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 || digits > 9 {
            return None;
        }
        nanos = s[pos + 1..pos + 1 + digits].parse::<u32>().ok()? * 10u32.pow(9 - digits as u32);
        pos += 1 + digits;
    }
    let offset_seconds = match b.get(pos)? {
        b'Z' if pos + 1 == b.len() => 0,
        sign @ (b'+' | b'-') if pos + 6 == b.len() => {
            expect(pos + 3, b':')?;
            let (oh, om) = (num(pos + 1, 2)?, num(pos + 4, 2)?);
            if oh > 18 || om > 59 {
                return None;
            }
            let total = oh * 3600 + om * 60;
            if *sign == b'+' {
                total
            } else {
                -total
            }
        }
        _ => return None,
    };
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) || minute > 59 || second > 60 {
        return None;
    }
    if hour > 24 || (hour == 24 && (minute != 0 || second != 0 || nanos != 0)) {
        return None;
    }
    if second == 60 {
        second = 59;
    }
    let seconds = days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second - offset_seconds;
    Some((seconds, nanos))
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `GithubUpdateChecker`: checks at most once per instance, on a background thread.
pub struct GithubUpdateChecker {
    config: UpdateCheckerConfig,
    current_version: String,
    source: Arc<dyn ReleaseSource + Send + Sync>,
    has_checked: AtomicBool,
}

impl GithubUpdateChecker {
    pub fn new(current_version: &str) -> Self {
        Self::with(UpdateCheckerConfig::default(), current_version, Arc::new(HttpReleaseSource))
    }

    pub fn with(
        config: UpdateCheckerConfig,
        current_version: &str,
        source: Arc<dyn ReleaseSource + Send + Sync>,
    ) -> Self {
        Self { config, current_version: current_version.to_owned(), source, has_checked: AtomicBool::new(false) }
    }

    /// Runs the check on a new thread and calls `on_update` if a newer release exists. Later calls do nothing.
    /// Failures are logged to stderr like Java does, except a repo with no stable release yet, which is normal for
    /// a new fork. The returned handle is for tests and shutdown.
    pub fn check(&self, on_update: impl FnOnce(VersionUrl) + Send + 'static) -> Option<std::thread::JoinHandle<()>> {
        if self.has_checked.swap(true, Ordering::SeqCst) {
            return None;
        }
        let source = Arc::clone(&self.source);
        let config = self.config.clone();
        let current = self.current_version.clone();
        Some(std::thread::spawn(move || match check_for_updates(source.as_ref(), &config, &current) {
            Ok(Some(url)) => on_update(url),
            Ok(None) | Err(UpdateError::NoStableRelease) => {}
            Err(e) => log::warn!("Update check failed: {e}"),
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    struct Canned(String, Mutex<Vec<String>>);

    impl Canned {
        fn new(body: &str) -> Self {
            Canned(body.to_owned(), Mutex::new(Vec::new()))
        }
    }

    impl ReleaseSource for Canned {
        fn fetch(&self, url: &str) -> Result<String, UpdateError> {
            self.1.lock().unwrap().push(url.to_owned());
            Ok(self.0.clone())
        }
    }

    fn release(tag: &str, prerelease: bool, published: &str, assets: &[&str]) -> String {
        let assets: Vec<String> = assets
            .iter()
            .map(|a| format!(r#"{{"name":"{a}","browser_download_url":"https://example.com/{tag}/{a}"}}"#))
            .collect();
        format!(
            r#"{{"tag_name":"{tag}","prerelease":{prerelease},"published_at":"{published}","html_url":"https://example.com/releases/{tag}","assets":[{}]}}"#,
            assets.join(",")
        )
    }

    fn releases(items: &[String]) -> Canned {
        Canned::new(&format!("[{}]", items.join(",")))
    }

    fn jar_config() -> UpdateCheckerConfig {
        UpdateCheckerConfig { asset_suffix: ".jar".into(), ..Default::default() }
    }

    fn check(source: &Canned, current: &str) -> Result<Option<VersionUrl>, UpdateError> {
        check_for_updates(source, &jar_config(), current)
    }

    fn java_data() -> Value {
        serde_json::from_str(include_str!("../tests/java_update_checker.json")).unwrap()
    }

    #[test]
    fn semantic_versions_match_java() {
        for case in java_data()["versions"].as_array().unwrap() {
            let expected: Option<Vec<i32>> =
                case[1].as_array().map(|a| a.iter().map(|v| v.as_i64().unwrap() as i32).collect());
            assert_eq!(semantic_version(case[0].as_str().unwrap()), expected, "{}", case[0]);
        }
    }

    #[test]
    fn version_comparison_matches_java() {
        for case in java_data()["compare"].as_array().unwrap() {
            let a = semantic_version(case[0].as_str().unwrap());
            let b = semantic_version(case[1].as_str().unwrap());
            assert_eq!(
                compare_versions(a.as_deref(), b.as_deref()) as i64,
                case[2].as_i64().unwrap(),
                "{} vs {}",
                case[0],
                case[1]
            );
        }
    }

    #[test]
    fn instants_match_java() {
        for case in java_data()["instants"].as_array().unwrap() {
            let expected = case[1].as_array().map(|a| (a[0].as_i64().unwrap(), a[1].as_u64().unwrap() as u32));
            assert_eq!(parse_instant(case[0].as_str().unwrap()), expected, "{}", case[0]);
        }
    }

    #[test]
    fn default_repository_is_the_fork() {
        assert_eq!(
            UpdateCheckerConfig::default().releases_url(),
            "https://api.github.com/repos/MartyJRE/oxeye/releases"
        );
        let source = releases(&[release("v1.0.0", false, "2024-01-01T00:00:00Z", &["a.jar"])]);
        let config = UpdateCheckerConfig { owner: "me".into(), repo: "fork".into(), ..jar_config() };
        check_for_updates(&source, &config, "1.0.0").unwrap();
        assert_eq!(source.1.lock().unwrap()[0], "https://api.github.com/repos/me/fork/releases");
    }

    #[test]
    fn reports_newer_release() {
        let source =
            releases(&[release("1.6.0", false, "2024-05-01T00:00:00Z", &["notes.txt", "Ninjabrain-Bot-1.6.0.jar"])]);
        let found = check(&source, "1.5.2").unwrap().unwrap();
        assert_eq!(found.tag, "1.6.0");
        assert_eq!(found.url, "https://example.com/1.6.0/Ninjabrain-Bot-1.6.0.jar");
        assert_eq!(found.html_url, "https://example.com/releases/1.6.0");
    }

    #[test]
    fn up_to_date_or_newer_locally_reports_nothing() {
        let source = releases(&[release("1.5.2", false, "2024-05-01T00:00:00Z", &["a.jar"])]);
        assert_eq!(check(&source, "1.5.2"), Ok(None));
        assert_eq!(check(&source, "1.5.3"), Ok(None));
        assert_eq!(check(&source, "v1.5.2"), Ok(None));
    }

    #[test]
    fn picks_latest_published_stable_release() {
        let source = releases(&[
            release("1.4.0", false, "2023-01-01T00:00:00Z", &["a.jar"]),
            release("1.7.0-beta", true, "2025-01-01T00:00:00Z", &["a.jar"]),
            release("1.6.0", false, "2024-06-01T00:00:00Z", &["a.jar"]),
            release("1.5.0", false, "2024-01-01T00:00:00Z", &["a.jar"]),
        ]);
        assert_eq!(check(&source, "1.5.2").unwrap().unwrap().tag, "1.6.0");
    }

    #[test]
    fn publication_time_not_version_decides_which_release_is_latest() {
        let source = releases(&[
            release("2.0.0", false, "2023-01-01T00:00:00Z", &["a.jar"]),
            release("1.9.0", false, "2024-01-01T00:00:00Z", &["a.jar"]),
        ]);
        assert_eq!(check(&source, "1.5.2").unwrap().unwrap().tag, "1.9.0");
    }

    #[test]
    fn failure_modes() {
        assert_eq!(check(&releases(&[]), "1.0.0"), Err(UpdateError::NoStableRelease));
        let only_pre = releases(&[release("2.0.0", true, "2024-01-01T00:00:00Z", &["a.jar"])]);
        assert_eq!(check(&only_pre, "1.0.0"), Err(UpdateError::NoStableRelease));
        let no_jar = releases(&[release("2.0.0", false, "2024-01-01T00:00:00Z", &["a.exe"])]);
        assert_eq!(check(&no_jar, "1.0.0"), Err(UpdateError::NoMatchingAsset));
        // an up-to-date client does not need an asset to exist
        assert_eq!(check(&no_jar, "2.0.0"), Ok(None));
        assert!(matches!(check(&Canned::new("not json"), "1.0.0"), Err(UpdateError::Json(_))));
        assert!(matches!(check(&Canned::new("{}"), "1.0.0"), Err(UpdateError::Json(_))));
        let bad_time = releases(&[release("2.0.0", false, "yesterday", &["a.jar"])]);
        assert!(matches!(check(&bad_time, "1.0.0"), Err(UpdateError::InvalidTimestamp(_))));
        let no_assets = Canned::new(
            r#"[{"tag_name":"1.0.0","prerelease":false,"published_at":"2024-01-01T00:00:00Z","html_url":"x"}]"#,
        );
        assert_eq!(check(&no_assets, "1.0.0"), Err(UpdateError::MissingField("assets")));
    }

    #[test]
    fn a_prerelease_build_is_offered_the_stable_release_of_its_version() {
        let source = releases(&[release("v0.1.0", false, "2024-05-01T00:00:00Z", &["a.jar"])]);
        assert_eq!(check(&source, "0.1.0-alpha.1").unwrap().unwrap().tag, "v0.1.0");
        assert_eq!(check(&source, "0.1.0"), Ok(None));
        assert_eq!(check(&source, "0.1.1-alpha.1"), Ok(None));
        let prerelease_tag = releases(&[release("v0.1.0-rc.1", false, "2024-05-01T00:00:00Z", &["a.jar"])]);
        assert_eq!(check(&prerelease_tag, "0.1.0-alpha.1"), Ok(None));
    }

    #[test]
    fn links_that_are_not_https_are_refused() {
        for (asset_url, html_url) in [
            ("file:///Applications/Calculator.app", "https://example.com/r"),
            ("https://example.com/a.jar", "javascript:alert(1)"),
            ("http://example.com/a.jar", "https://example.com/r"),
        ] {
            let source = Canned::new(&format!(
                r#"[{{"tag_name":"2.0.0","prerelease":false,"published_at":"2024-01-01T00:00:00Z","html_url":"{html_url}",
                "assets":[{{"name":"a.jar","browser_download_url":"{asset_url}"}}]}}]"#
            ));
            assert!(matches!(check(&source, "1.0.0"), Err(UpdateError::MissingField(_))), "{asset_url} {html_url}");
        }
    }

    #[test]
    fn asset_suffix_is_configurable() {
        let source = releases(&[release("2.0.0", false, "2024-01-01T00:00:00Z", &["bot.jar", "bot-x86_64.exe"])]);
        let config = UpdateCheckerConfig { asset_suffix: ".exe".into(), ..Default::default() };
        let found = check_for_updates(&source, &config, "1.0.0").unwrap().unwrap();
        assert!(found.url.ends_with("bot-x86_64.exe"));
    }

    #[test]
    fn default_suffix_picks_this_os_installer() {
        let names = [
            "oxeye-2.0.0-macos-universal.dmg",
            "oxeye-2.0.0-windows-x64-setup.exe",
            "oxeye-2.0.0-windows-x64.zip",
            "oxeye-2.0.0-linux-x86_64.AppImage",
            "oxeye-2.0.0-linux-amd64.deb",
        ];
        let source = releases(&[release("2.0.0", false, "2024-01-01T00:00:00Z", &names)]);
        let found = check_for_updates(&source, &UpdateCheckerConfig::default(), "1.0.0").unwrap().unwrap();
        let expected = if cfg!(target_os = "macos") {
            "macos-universal.dmg"
        } else if cfg!(target_os = "windows") {
            "windows-x64-setup.exe"
        } else {
            "linux-x86_64.AppImage"
        };
        assert!(found.url.ends_with(expected), "{}", found.url);
    }

    #[test]
    fn checker_runs_once_and_calls_back() {
        let source = Arc::new(releases(&[release("9.0.0", false, "2024-01-01T00:00:00Z", &["a.jar"])]));
        struct Shared(Arc<Canned>);
        impl ReleaseSource for Shared {
            fn fetch(&self, url: &str) -> Result<String, UpdateError> {
                self.0.fetch(url)
            }
        }
        let checker = GithubUpdateChecker::with(jar_config(), "1.0.0", Arc::new(Shared(source.clone())));
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = checker.check(move |v| tx.send(v).unwrap()).expect("first call checks");
        handle.join().unwrap();
        assert_eq!(rx.recv().unwrap().tag, "9.0.0");
        assert!(checker.check(|_| panic!("must not run twice")).is_none());
        assert_eq!(source.1.lock().unwrap().len(), 1);
    }
}
