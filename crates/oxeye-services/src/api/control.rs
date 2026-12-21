//! The control side of the API: commands that change the model, behind the "allow control" preference.
//!
//! Anything that can reach the port could press the hotkeys, so a request is only served when the preference is on,
//! comes from this machine and does not look like a web page's: browsers attach `Origin` or `Sec-Fetch-Site` to
//! cross-site requests, and a `Host` that is not a loopback name is a DNS rebinding attempt.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use oxeye_core::model::input_data::Hotkey;
use tiny_http::Request;

/// How often one `input-keys` entry may repeat, as in upstream's Input API.
pub const MAX_KEY_REPEATS: u32 = 50;
/// Upper bound of a request body; a clipboard string is at most 1000 characters.
pub const MAX_BODY_BYTES: usize = 16 * 1024;
/// The clipboard reader looks at no more than this many characters.
pub const MAX_CLIPBOARD_CHARS: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiCommand {
    Hotkey(Hotkey),
    /// Text as if copied to the clipboard.
    Clipboard(String),
}

/// Receives commands on a server thread; it must not block on the model's lock (see `ApiServer::drop`).
pub type CommandHandler = Arc<dyn Fn(ApiCommand) + Send + Sync>;

#[derive(Clone)]
pub struct Control {
    pub handler: CommandHandler,
    pub allowed: Arc<AtomicBool>,
}

impl Control {
    pub fn is_allowed(&self) -> bool {
        self.allowed.load(Ordering::SeqCst)
    }
}

/// `/api/v1/action/<name>`.
pub fn action_hotkey(name: &str) -> Option<Hotkey> {
    Some(match name {
        "reset" => Hotkey::Reset,
        "undo" => Hotkey::Undo,
        "redo" => Hotkey::Redo,
        "increment" => Hotkey::Increment,
        "decrement" => Hotkey::Decrement,
        "toggle-alt-std" => Hotkey::AltStd,
        "toggle-boat" => Hotkey::Boat,
        "toggle-mod360" => Hotkey::Mod360,
        "toggle-lock" => Hotkey::Lock,
        "ignore-last" => Hotkey::ToggleIgnoreLastThrow,
        "keep-last" => Hotkey::KeepOnlyMostRecentThrow,
        _ => return None,
    })
}

/// The preference names that upstream's `input-keys` endpoint takes.
fn preference_hotkey(name: &str) -> Option<Hotkey> {
    Some(match name {
        "hotkey_increment" => Hotkey::Increment,
        "hotkey_decrement" => Hotkey::Decrement,
        "hotkey_reset" => Hotkey::Reset,
        "hotkey_undo" => Hotkey::Undo,
        "hotkey_redo" => Hotkey::Redo,
        "hotkey_alt_std" => Hotkey::AltStd,
        "hotkey_lock" => Hotkey::Lock,
        "hotkey_boat" => Hotkey::Boat,
        "hotkey_mod_360" => Hotkey::Mod360,
        "hotkey_toggle_aa_mode" => Hotkey::ToggleAllAdvancementsMode,
        "hotkey_toggle_ignore" => Hotkey::ToggleIgnoreLastThrow,
        "hotkey_keep_last" => Hotkey::KeepOnlyMostRecentThrow,
        "hotkey_increment_n" => Hotkey::IncrementByN,
        "hotkey_decrement_n" => Hotkey::DecrementByN,
        "hotkey_half_increment" => Hotkey::HalfIncrement,
        "hotkey_half_decrement" => Hotkey::HalfDecrement,
        _ => return None,
    })
}

/// Upstream's `input-keys` body: a JSON array of hotkey names, each optionally `[name, count]`. `None` when the body
/// is not of that shape or names an unknown hotkey.
pub fn parse_input_keys(body: &str) -> Option<Vec<Hotkey>> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let mut hotkeys = Vec::new();
    for entry in value.as_array()? {
        let (name, count) = match entry {
            serde_json::Value::String(name) => (name.as_str(), 1),
            serde_json::Value::Array(pair) if pair.len() == 2 => {
                (pair[0].as_str()?, u32::try_from(pair[1].as_u64()?).ok()?.min(MAX_KEY_REPEATS))
            }
            _ => return None,
        };
        let hotkey = preference_hotkey(name)?;
        hotkeys.extend(std::iter::repeat_n(hotkey, count as usize));
    }
    Some(hotkeys)
}

/// Why a control request is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Disabled,
    NotLocal,
}

impl Refusal {
    pub fn message(self) -> &'static str {
        match self {
            Refusal::Disabled => "API control is switched off in the settings",
            Refusal::NotLocal => "API control only accepts requests made on this computer",
        }
    }
}

pub fn authorize(control: Option<&Control>, request: &Request) -> Result<(), Refusal> {
    if !control.is_some_and(Control::is_allowed) {
        return Err(Refusal::Disabled);
    }
    let headers: Vec<(String, String)> =
        request.headers().iter().map(|h| (h.field.as_str().to_string(), h.value.to_string())).collect();
    if is_local_request(request.remote_addr(), &headers) {
        Ok(())
    } else {
        Err(Refusal::NotLocal)
    }
}

fn is_local_request(remote: Option<&SocketAddr>, headers: &[(String, String)]) -> bool {
    let header = |name: &str| headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str());
    remote.is_some_and(|addr| addr.ip().to_canonical().is_loopback())
        && header("Origin").is_none()
        && header("Sec-Fetch-Site").is_none_or(|site| site.eq_ignore_ascii_case("none"))
        && header("Host").is_none_or(is_loopback_host)
}

fn is_loopback_host(host: &str) -> bool {
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(rest),
        None => host.rsplit_once(':').map_or(host, |(name, _)| name),
    };
    name.eq_ignore_ascii_case("localhost") || name.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn every_action_name_maps_to_a_hotkey() {
        for name in [
            "reset",
            "undo",
            "redo",
            "increment",
            "decrement",
            "toggle-alt-std",
            "toggle-boat",
            "toggle-mod360",
            "toggle-lock",
            "ignore-last",
            "keep-last",
        ] {
            assert!(action_hotkey(name).is_some(), "{name}");
        }
        assert_eq!(action_hotkey("Reset"), None);
        assert_eq!(action_hotkey("minimize"), None);
    }

    #[test]
    fn input_keys_follow_the_upstream_body_format() {
        assert_eq!(
            parse_input_keys(r#"[["hotkey_increment", 3], "hotkey_reset", ["hotkey_undo", 500]]"#).unwrap().len(),
            3 + 1 + MAX_KEY_REPEATS as usize
        );
        assert_eq!(parse_input_keys("[]"), Some(vec![]));
        for bad in ["", "{}", r#"["nope"]"#, r#"[["hotkey_reset"]]"#, r#"[["hotkey_reset", -1]]"#, "[1]"] {
            assert_eq!(parse_input_keys(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_local_non_browser_requests_pass() {
        let local: SocketAddr = "127.0.0.1:50000".parse().unwrap();
        let v6: SocketAddr = "[::1]:50000".parse().unwrap();
        let mapped: SocketAddr = "[::ffff:127.0.0.1]:50000".parse().unwrap();
        let lan: SocketAddr = "192.168.1.5:50000".parse().unwrap();
        let host = headers(&[("Host", "localhost:52533")]);
        assert!(is_local_request(Some(&local), &host));
        assert!(is_local_request(Some(&v6), &headers(&[("Host", "[::1]:52533")])));
        assert!(is_local_request(Some(&mapped), &headers(&[("Host", "127.0.0.1:52533")])));
        assert!(is_local_request(Some(&local), &[]));
        assert!(!is_local_request(Some(&lan), &host));
        assert!(!is_local_request(None, &host));
        assert!(!is_local_request(Some(&local), &headers(&[("Host", "evil.example:52533")])));
        assert!(!is_local_request(
            Some(&local),
            &headers(&[("Host", "localhost"), ("Origin", "https://evil.example")])
        ));
        assert!(!is_local_request(Some(&local), &headers(&[("Sec-Fetch-Site", "cross-site")])));
        assert!(is_local_request(Some(&local), &headers(&[("Sec-Fetch-Site", "none")])));
    }
}
