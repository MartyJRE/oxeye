//! The HTTP API against the Java oracle: real HTTP round trips on an ephemeral port, with the response bodies and event
//! streams recorded from the Java server (`fixtures/api/`).

#[path = "../../oxeye-input/tests/support/mod.rs"]
mod support;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use oxeye_core::model::datastate::alladvancements::AllAdvancementsStructureType;
use oxeye_core::model::input_data::Hotkey;
use oxeye_core::preferences::{AllAdvancementsToggleType, AngleAdjustmentType};
use oxeye_core::version::McVersion;
use oxeye_services::api::{ApiService, ApiSnapshot};
use serde_json::Value;
use support::Harness;

const VERSION: &str = "1.5.2";

fn fixture(name: &str) -> Value {
    let path = format!("{}/../../fixtures/api/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap()
}

// ---- driving a model like the Java session runner ------------------------------------------------------------------

fn new_session() -> Harness {
    let mut harness = Harness::new();
    harness.enter_new_world();
    harness.update_preferences(|p| {
        p.information_mismeasure_enabled = true;
        p.information_direction_help_enabled = true;
        p.information_combined_certainty_enabled = true;
        p.information_portal_linking_enabled = true;
    });
    harness
}

fn set_preference(session: &mut Harness, name: &str, value: &Value) {
    let f = || value.as_f64().unwrap();
    let b = || value.as_bool().unwrap();
    let s = || value.as_str().unwrap().to_owned();
    session.update_preferences(|p| match name {
        "sigma" => p.sigma = f() as f32,
        "sigma_alt" => p.sigma_alt = f() as f32,
        "sigma_manual" => p.sigma_manual = f() as f32,
        "sigma_boat" => p.sigma_boat = f() as f32,
        "sensitivity" => p.sensitivity_automatic = f(),
        "sensitivity_manual" => p.sensitivity_manual = f() as f32,
        "crosshair_correction" => p.crosshair_correction = f(),
        "resolution_height" => p.resolution_height = f() as f32,
        "boat_error" => p.boat_error_limit = f() as f32,
        "use_alt_std" => p.use_alt_std = b(),
        "use_precise_angle" => p.use_precise_angle = b(),
        "use_adv_statistics" => p.use_adv_statistics = b(),
        "all_advancements" => p.all_advancements = b(),
        "one_dot_twenty_plus_aa" => p.one_dot_twenty_plus_aa = b(),
        "mc_version" => {
            p.mc_version = if s() == "POST_119" { McVersion::Post119 } else { McVersion::Pre119 };
        }
        "angle_adjustment_type" => {
            p.angle_adjustment_type = match s().as_str() {
                "TALL" => AngleAdjustmentType::Tall,
                "CUSTOM" => AngleAdjustmentType::Custom,
                _ => AngleAdjustmentType::Subpixel,
            }
        }
        "aa_toggle_type" => {
            p.all_advancements_toggle_type =
                if s() == "Hotkey" { AllAdvancementsToggleType::Hotkey } else { AllAdvancementsToggleType::Automatic }
        }
        other => panic!("unknown preference {other}"),
    });
}

fn run_op(session: &mut Harness, op: &Value) {
    match op["op"].as_str().unwrap() {
        "set" => set_preference(session, op["name"].as_str().unwrap(), &op["value"]),
        "clipboard" => session.set_clipboard(op["text"].as_str().unwrap()),
        "increment" => session.trigger_hotkey(Hotkey::Increment),
        "decrement" => session.trigger_hotkey(Hotkey::Decrement),
        "alt_std" => session.trigger_hotkey(Hotkey::AltStd),
        "reset" => session.trigger_hotkey(Hotkey::Reset),
        "undo" => session.trigger_hotkey(Hotkey::Undo),
        "redo" => session.trigger_hotkey(Hotkey::Redo),
        "lock" => session.trigger_hotkey(Hotkey::Lock),
        "boat" => session.trigger_hotkey(Hotkey::Boat),
        "mod360" => session.trigger_hotkey(Hotkey::Mod360),
        "toggle_aa" => session.trigger_hotkey(Hotkey::ToggleAllAdvancementsMode),
        "enter_end" => session.enter_end(),
        "reset_button" => session.reset_calculator(),
        other => panic!("unknown op {other}"),
    }
}

fn service() -> ApiService {
    ApiService::with_port(VERSION, 0)
}

/// A session with the HTTP server enabled; `sync` starts it.
fn serving(mut h: Harness) -> (Harness, ApiService, SocketAddr) {
    h.update_preferences(|p| p.enable_http_server = true);
    let mut api = service();
    api.sync(&h.model);
    let port = api.server().expect("server started").local_addr().port();
    (h, api, SocketAddr::from(([127, 0, 0, 1], port)))
}

// ---- a bare HTTP/1.1 client ----------------------------------------------------------------------------------------

struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Response {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    fn text(&self) -> String {
        String::from_utf8(self.body.clone()).unwrap()
    }
}

fn request(addr: SocketAddr, method: &str, path: &str) -> Response {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    parse_response(&raw, method == "HEAD")
}

fn parse_response(raw: &[u8], head_only: bool) -> Response {
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").expect("response head");
    let head = std::str::from_utf8(&raw[..split]).unwrap();
    let mut lines = head.split("\r\n");
    let status = lines.next().unwrap().split(' ').nth(1).unwrap().parse().unwrap();
    let headers: Vec<(String, String)> = lines
        .map(|l| {
            let (k, v) = l.split_once(':').unwrap();
            (k.trim().to_owned(), v.trim().to_owned())
        })
        .collect();
    let rest = &raw[split + 4..];
    let chunked = headers.iter().any(|(k, v)| k.eq_ignore_ascii_case("transfer-encoding") && v == "chunked");
    let body = if head_only {
        Vec::new()
    } else if chunked {
        dechunk(rest).0
    } else {
        rest.to_vec()
    };
    Response { status, headers, body }
}

/// Decodes as many complete chunks as `raw` holds; the flag says whether the terminating chunk was seen.
fn dechunk(raw: &[u8]) -> (Vec<u8>, bool) {
    let mut body = Vec::new();
    let mut at = 0;
    loop {
        let Some(line_end) = raw[at..].windows(2).position(|w| w == b"\r\n") else { return (body, false) };
        let len = usize::from_str_radix(std::str::from_utf8(&raw[at..at + line_end]).unwrap(), 16).unwrap();
        at += line_end + 2;
        if len == 0 {
            return (body, true);
        }
        if raw.len() < at + len + 2 {
            return (body, false);
        }
        body.extend_from_slice(&raw[at..at + len]);
        at += len + 2;
    }
}

fn get(addr: SocketAddr, path: &str) -> Response {
    request(addr, "GET", path)
}

/// Opens an event stream and delivers the decoded stream text in pieces as it arrives.
fn subscribe(addr: SocketAddr, path: &str) -> (Response, mpsc::Receiver<String>) {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write!(stream, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    let split = loop {
        let n = stream.read(&mut buf).unwrap();
        assert!(n > 0, "stream closed before the response head");
        raw.extend_from_slice(&buf[..n]);
        if let Some(p) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break p + 4;
        }
    };
    let head = parse_response(&raw[..split], true);
    let (sender, receiver) = mpsc::channel();
    let mut pending = raw[split..].to_vec();
    thread::spawn(move || {
        let mut sent = 0;
        loop {
            let (decoded, done) = dechunk(&pending);
            if decoded.len() > sent {
                let _ = sender.send(String::from_utf8(decoded[sent..].to_vec()).unwrap());
                sent = decoded.len();
            }
            if done {
                return;
            }
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => return,
                Ok(n) => pending.extend_from_slice(&buf[..n]),
            }
        }
    });
    (head, receiver)
}

fn events(text: &str) -> Vec<String> {
    text.split("\n\n")
        .filter(|e| !e.is_empty())
        .map(|e| e.strip_prefix("data: ").expect("data: prefix").to_owned())
        .collect()
}

fn next_events(receiver: &mpsc::Receiver<String>, wait: Duration) -> Vec<String> {
    let mut text = String::new();
    while let Ok(piece) = receiver.recv_timeout(wait) {
        text.push_str(&piece);
    }
    events(&text)
}

// ---- comparing with Java -------------------------------------------------------------------------------------------

/// Splits a JSON text into its structure (numbers replaced by `#`) and its number tokens.
fn skeleton(json: &str) -> (String, Vec<String>) {
    let mut structure = String::new();
    let mut numbers = Vec::new();
    let mut chars = json.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            structure.push(c);
            if c == '\\' {
                structure.push(chars.next().unwrap());
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            structure.push(c);
        } else if c == '-' || c.is_ascii_digit() {
            let mut token = c.to_string();
            while let Some(&n) = chars.peek() {
                if n.is_ascii_digit() || matches!(n, '.' | 'e' | 'E' | '+' | '-') {
                    token.push(n);
                    chars.next();
                } else {
                    break;
                }
            }
            structure.push('#');
            numbers.push(token);
        } else {
            structure.push(c);
        }
    }
    (structure, numbers)
}

/// Whether `actual` and `expected` are the same document: identical structure and key order, numbers byte-identical or
/// (for values the Rust math computes) within the fixtures' 1e-9 relative tolerance and the same notation. Returns
/// whether the two are byte-identical.
fn assert_same_json(what: &str, actual: &str, expected: &str) -> bool {
    if actual == expected {
        return true;
    }
    let (actual_structure, actual_numbers) = skeleton(actual);
    let (expected_structure, expected_numbers) = skeleton(expected);
    assert_eq!(actual_structure, expected_structure, "{what}\nactual:   {actual}\nexpected: {expected}");
    for (a, e) in actual_numbers.iter().zip(&expected_numbers) {
        if a == e {
            continue;
        }
        let (x, y): (f64, f64) = (a.parse().unwrap(), e.parse().unwrap());
        let close = (x - y).abs() <= 1e-9 * y.abs().max(1e-3);
        let notation = |s: &str| (s.contains('.'), s.contains('E'));
        assert!(close, "{what}: {a} vs {e}\nactual:   {actual}\nexpected: {expected}");
        assert_eq!(notation(a), notation(e), "{what}: notation of {a} vs {e}");
    }
    false
}

// ---- tests ported from ApiV1IntegrationTests ----------------------------------------------------------------------

fn body(addr: SocketAddr, path: &str) -> String {
    let response = get(addr, path);
    assert_eq!(response.status, 200);
    response.text()
}

#[test]
fn stronghold() {
    let mut h = Harness::new().with_pro_settings();
    h.update_preferences(|p| p.sigma_alt = 0.005);
    h.set_clipboard("/execute in minecraft:overworld run tp @s 1213.26 71.00 -318.63 -45.53 -31.39");
    h.set_clipboard("/execute in minecraft:overworld run tp @s 1212.65 69.00 -318.01 -45.53 -31.52");
    h.input_standard_deviation_toggle();
    let (_h, _api, addr) = serving(h);

    let response = get(addr, "/api/v1/stronghold");
    assert_eq!(response.status, 200);
    let root: Value = serde_json::from_str(&response.text()).unwrap();

    let eye_throws = root["eyeThrows"].as_array().unwrap();
    assert_eq!(eye_throws.len(), 2);
    let close = |v: &Value, e: f64| assert!((v.as_f64().unwrap() - e).abs() < 1e-9 * e.abs().max(1.0), "{v} vs {e}");
    let t1 = &eye_throws[0];
    close(&t1["xInOverworld"], 1213.26);
    close(&t1["angleWithoutCorrection"], -45.529992377906794);
    close(&t1["zInOverworld"], -318.63);
    close(&t1["angle"], -45.529992377906794);
    close(&t1["correction"], 0.0);
    close(&t1["correctionIncrements"], 0.0);
    close(&t1["error"], -0.01593748756458524);
    assert_eq!(t1["type"], "NORMAL");
    let t2 = &eye_throws[1];
    close(&t2["xInOverworld"], 1212.65);
    close(&t2["zInOverworld"], -318.01);
    close(&t2["error"], 0.015504548661041895);
    assert_eq!(t2["type"], "NORMAL_WITH_ALT_STD");

    assert_eq!(root["resultType"], "TRIANGULATION");
    let player = &root["playerPosition"];
    close(&player["xInOverworld"], 1212.65);
    assert_eq!(player["isInOverworld"], true);
    assert_eq!(player["isInNether"], false);
    close(&player["horizontalAngle"], -45.53);
    close(&player["zInOverworld"], -318.01);

    let predictions = root["predictions"].as_array().unwrap();
    assert_eq!(predictions.len(), 5);
    close(&predictions[0]["overworldDistance"], 1579.2960908582024);
    close(&predictions[0]["certainty"], 0.8287273194603837);
    assert_eq!(predictions[0]["chunkX"], 146);
    assert_eq!(predictions[0]["chunkZ"], 49);
}

#[test]
fn all_advancements() {
    let mut h = Harness::new().with_all_advancements_settings();
    h.set_clipboard("/execute in minecraft:overworld run tp @s 1477.68 70.00 -211.29 -103.76 -31.31");
    h.enter_new_world();
    h.enter_end();
    h.set_clipboard("/execute in minecraft:overworld run tp @s -214.50 71.00 185.50 0.00 0.00");
    h.set_clipboard("/execute in minecraft:overworld run tp @s 3357.69 55.29 3693.87 -48.99 50.06");
    let (_h, _api, addr) = serving(h);

    let expected = concat!(
        r#"{"generalLocation":{},"spawn":{"overworldDistance":5007,"xInOverworld":-215,"zInOverworld":185,"travelAngle":134.48365647425098},"#,
        r#""cityQuery":{},"monument":{"overworldDistance":1,"xInOverworld":3357,"zInOverworld":3693,"travelAngle":141.5819446551723},"#,
        r#""shulkerTransport":{},"stronghold":{"overworldDistance":4247,"xInOverworld":2212,"zInOverworld":-396,"travelAngle":164.35091545590393},"#,
        r#""deepDark":{},"isAllAdvancementsModeEnabled":true,"outpost":{}}"#
    );
    assert_same_json("all-advancements", &body(addr, "/api/v1/all-advancements"), expected);
}

#[test]
fn blind() {
    let mut h = Harness::new();
    h.set_clipboard("/execute in minecraft:the_nether run tp @s -217.82 85.00 6.88 -133.68 81.14");
    let (_h, _api, addr) = serving(h);

    let actual = body(addr, "/api/v1/blind");
    let blind = &serde_json::from_str::<Value>(&actual).unwrap()["blindResult"];
    assert_eq!(blind["evaluation"], "EXCELLENT");
    assert_eq!(blind["xInNether"], -217.82);
    assert_eq!(blind["zInNether"], 6.88);
    assert_eq!(blind["highrollThreshold"], 400);
    assert!((blind["highrollProbability"].as_f64().unwrap() - 0.10197).abs() < 1e-5);
    assert!(
        actual.starts_with(r#"{"isBlindModeEnabled":true,"hasDivine":false,"blindResult":{"evaluation":"EXCELLENT","#)
    );
}

#[test]
fn divine() {
    let mut h = Harness::new();
    h.set_clipboard("/setblock 5 73 0 minecraft:bone_block[axis=y]");
    let (_h, _api, addr) = serving(h);

    let expected = r#"{"isDivineModeEnabled":true,"divineResult":{"formattedSafeCoords":"(-142, 213), (-113, -230), (255, 17)","formattedHighrollCoords":"(-106, 158), (-84, -170), (190, 12)","fossilXCoordinate":5}}"#;
    assert_eq!(body(addr, "/api/v1/divine"), expected);
}

#[test]
fn boat() {
    let mut h = Harness::new().with_boat_settings();
    h.trigger_hotkey(Hotkey::Boat);
    h.set_clipboard("/execute in minecraft:overworld run tp @s 1274.04 92.55 1064.56 -77.34375 32.82");
    let (_h, _api, addr) = serving(h);

    assert_eq!(body(addr, "/api/v1/boat"), r#"{"boatAngle":-77.34375,"boatState":"VALID"}"#);
}

#[test]
fn information_messages() {
    let mut h =
        Harness::new().with_pro_settings().with_all_information_messages_settings().with_mc_version(McVersion::Pre119);
    h.set_active_world(Some(oxeye_core::model::input_data::MinecraftWorld {
        instance_name: "directory".into(),
        name: "worldName".into(),
        mc_version: Some(McVersion::Post119),
        has_entered_end: false,
    }));
    h.set_clipboard("/execute in minecraft:overworld run tp @s 2408 65.00 8 0 -31.87");
    h.set_clipboard("/execute in minecraft:overworld run tp @s 2408 65.00 9 0.02 -31.87");
    let (_h, _api, addr) = serving(h);

    let expected = concat!(
        r#"{"informationMessages":["#,
        r#"{"severity":"WARNING","type":"MC_VERSION","message":"Detected wrong Minecraft version, make sure the correct version is chosen in the settings."},"#,
        r#"{"severity":"WARNING","type":"PORTAL_LINKING","message":"You might not be able to nether travel into the stronghold due to portal linking."},"#,
        r#"{"severity":"WARNING","type":"MISMEASURE","message":"Detected unusually large errors, you probably mismeasured or your standard deviation is too low."},"#,
        r#"{"severity":"INFO","type":"COMBINED_CERTAINTY","message":"Nether coords (300, 3) have <span style=\"color:#00CE29;\">86.1%<\/span> chance to hit the stronghold (it is between the top 2 offsets)."},"#,
        r#"{"severity":"INFO","type":"NEXT_THROW_DIRECTION","message":"Go left 1 blocks, or right 1 blocks, for ~95% certainty after next measurement."}"#,
        r#"]}"#
    );
    assert_same_json("information-messages", &body(addr, "/api/v1/information-messages"), expected);
}

#[test]
fn version_and_ping() {
    let (_h, _api, addr) = serving(Harness::new());
    assert_eq!(body(addr, "/api/v1/version"), format!(r#"{{"version":"{VERSION}"}}"#));
    let ping = get(addr, "/api/v1/ping");
    assert_eq!(ping.status, 200);
    assert_eq!(ping.text(), "Ninjabrain Bot HTTP server is active!");
    assert_eq!(ping.header("Access-Control-Allow-Origin"), Some("*"));
}

#[test]
fn subscribe_pushes_new_data_when_modified() {
    let (mut h, mut api, addr) = serving(Harness::new().with_boat_settings());
    // The boat starts out as NONE with the settings above.
    let (head, receiver) = subscribe(addr, "/api/v1/boat/events");
    assert_eq!(head.status, 200);
    assert_eq!(head.header("Content-Type"), Some("text/event-stream"));
    assert_eq!(head.header("Access-Control-Allow-Origin"), Some("*"));
    assert_eq!(next_events(&receiver, Duration::from_millis(500)), [r#"{"boatState":"NONE"}"#]);

    h.trigger_hotkey(Hotkey::Boat);
    api.sync(&h.model);
    assert_eq!(next_events(&receiver, Duration::from_millis(500)), [r#"{"boatState":"MEASURING"}"#]);
}

#[test]
fn subscribe_does_not_push_when_irrelevant_data_is_modified() {
    let (mut h, mut api, addr) = serving(Harness::new().with_boat_settings());
    let (_head, receiver) = subscribe(addr, "/api/v1/boat/events");
    assert_eq!(next_events(&receiver, Duration::from_millis(500)), [r#"{"boatState":"NONE"}"#]);

    h.set_clipboard("/execute in minecraft:overworld run tp @s -14.76 65.00 46.01 193.84 -31.23");
    api.sync(&h.model);
    assert_eq!(h.model.result_type(), oxeye_core::model::datastate::result_type::ResultType::Triangulation);
    assert!(next_events(&receiver, Duration::from_millis(500)).is_empty());
}

#[test]
fn subscribe_information_includes_all_messages() {
    let (mut h, mut api, addr) = serving(Harness::new().with_pro_settings().with_all_information_messages_settings());
    let (_head, receiver) = subscribe(addr, "/api/v1/information-messages/events");
    assert_eq!(next_events(&receiver, Duration::from_millis(500)), [r#"{"informationMessages":[]}"#]);

    h.set_clipboard("/execute in minecraft:overworld run tp @s 2408 65.00 9 0.02 -31.87");
    api.sync(&h.model);
    let pushed = next_events(&receiver, Duration::from_millis(500));
    assert_eq!(pushed.len(), 1);
    let messages: Value = serde_json::from_str(&pushed[0]).unwrap();
    let types: Vec<&str> =
        messages["informationMessages"].as_array().unwrap().iter().map(|m| m["type"].as_str().unwrap()).collect();
    assert_eq!(types, ["MISMEASURE", "PORTAL_LINKING", "COMBINED_CERTAINTY", "NEXT_THROW_DIRECTION"]);
}

#[test]
fn disabling_the_preference_stops_the_server_and_ends_streams() {
    let (mut h, mut api, addr) = serving(Harness::new());
    let (_head, receiver) = subscribe(addr, "/api/v1/boat/events");
    assert_eq!(next_events(&receiver, Duration::from_millis(500)).len(), 1);
    h.update_preferences(|p| p.enable_http_server = false);
    api.sync(&h.model);
    assert!(!api.is_running());
    assert!(receiver.recv_timeout(Duration::from_secs(5)).is_err(), "the stream must end");
    assert!(TcpStream::connect(addr).is_err(), "the port must be closed");

    h.update_preferences(|p| p.enable_http_server = true);
    api.sync(&h.model);
    assert!(api.is_running());
    let addr = SocketAddr::from(([127, 0, 0, 1], api.server().unwrap().local_addr().port()));
    assert_eq!(get(addr, "/api/v1/ping").status, 200);
}

#[test]
fn a_taken_port_is_reported_and_not_retried() {
    let taken = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    let mut h = Harness::new();
    h.update_preferences(|p| p.enable_http_server = true);
    let mut api = ApiService::with_port(VERSION, port);
    api.sync(&h.model);
    assert!(!api.is_running());
    assert!(api.error().is_some());
}

#[test]
fn nothing_runs_while_the_preference_is_off() {
    let h = Harness::new();
    let mut api = service();
    api.sync(&h.model);
    assert!(!api.is_running());
    assert!(api.error().is_none());
}

// ---- fixtures recorded from the Java server ------------------------------------------------------------------------

#[test]
fn routes_and_headers_match_java() {
    let fixture = fixture("http.json");
    let (_h, _api, addr) = serving(new_session());
    for r in fixture["requests"].as_array().unwrap() {
        let (method, path) = (r["method"].as_str().unwrap(), r["path"].as_str().unwrap());
        let response = request(addr, method, path);
        let what = format!("{method} {path}");
        assert_eq!(i64::from(response.status), r["status"].as_i64().unwrap(), "{what}");
        let expected_body = r["body"].as_str().unwrap();
        if method != "HEAD" {
            assert_eq!(response.text(), expected_body, "{what}");
        }
        let headers = &r["headers"];
        assert_eq!(
            response.header("Access-Control-Allow-Origin"),
            headers["Access-Control-Allow-Origin"].as_str(),
            "{what}"
        );
        assert_eq!(response.header("Content-Type"), headers["Content-Type"].as_str(), "{what}");
        if method != "HEAD" {
            assert_eq!(response.header("Transfer-Encoding"), headers["Transfer-Encoding"].as_str(), "{what}");
        }
    }
}

/// Rebuilds the snapshot from Java's own response bodies, so that the bytes tested are purely the serialisation.
fn snapshot_from_java(responses: &Value) -> ApiSnapshot {
    use oxeye_core::blind::BlindEvaluation;
    use oxeye_services::api::snapshot::*;
    let parse = |q: &str| serde_json::from_str::<Value>(responses[q].as_str().unwrap()).unwrap();
    let (stronghold, aa, blind, divine, boat, info) = (
        parse("stronghold"),
        parse("all-advancements"),
        parse("blind"),
        parse("divine"),
        parse("boat"),
        parse("information-messages"),
    );
    let f = |v: &Value| v.as_f64().unwrap();
    let i = |v: &Value| v.as_i64().unwrap() as i32;
    let player = &stronghold["playerPosition"];
    let structures = AllAdvancementsStructureType::ALL
        .iter()
        .map(|&t| {
            let key = {
                let name = t.name();
                format!("{}{}", name[..1].to_lowercase(), &name[1..])
            };
            let s = &aa[key.as_str()];
            let data = s.get("xInOverworld").map(|_| StructureData {
                x_in_overworld: f(&s["xInOverworld"]),
                z_in_overworld: f(&s["zInOverworld"]),
                overworld_distance: i(&s["overworldDistance"]),
                travel_angle: f(&s["travelAngle"]),
            });
            (t, data)
        })
        .collect();
    let b = &blind["blindResult"];
    let d = &divine["divineResult"];
    ApiSnapshot {
        result_type: serde_json::from_value(stronghold["resultType"].clone()).unwrap(),
        predictions: stronghold["predictions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| PredictionData {
                certainty: f(&p["certainty"]),
                chunk_x: i(&p["chunkX"]),
                chunk_z: i(&p["chunkZ"]),
                overworld_distance: f(&p["overworldDistance"]),
            })
            .collect(),
        eye_throws: stronghold["eyeThrows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| EyeThrowData {
                x_in_overworld: f(&t["xInOverworld"]),
                z_in_overworld: f(&t["zInOverworld"]),
                angle: f(&t["angle"]),
                angle_without_correction: f(&t["angleWithoutCorrection"]),
                correction: f(&t["correction"]),
                correction_increments: i(&t["correctionIncrements"]),
                error: f(&t["error"]),
                throw_type: serde_json::from_value(t["type"].clone()).unwrap(),
            })
            .collect(),
        player_position: player.get("xInOverworld").map(|_| PlayerPositionData {
            is_in_overworld: player["isInOverworld"].as_bool().unwrap(),
            is_in_nether: player["isInNether"].as_bool().unwrap(),
            x_in_overworld: f(&player["xInOverworld"]),
            z_in_overworld: f(&player["zInOverworld"]),
            horizontal_angle: f(&player["horizontalAngle"]),
        }),
        all_advancements_mode_enabled: aa["isAllAdvancementsModeEnabled"].as_bool().unwrap(),
        structures,
        has_divine: blind["hasDivine"].as_bool().unwrap(),
        blind_result: b.get("xInNether").map(|_| BlindData {
            x: f(&b["xInNether"]),
            z: f(&b["zInNether"]),
            highroll_probability: f(&b["highrollProbability"]),
            highroll_threshold: f(&b["highrollThreshold"]),
            average_distance: f(&b["averageDistance"]),
            improve_direction: f(&b["improveDirection"]),
            improve_distance: f(&b["improveDistance"]),
            evaluation: serde_json::from_value::<BlindEvaluation>(b["evaluation"].clone()).unwrap(),
        }),
        divine_result: d.get("fossilXCoordinate").map(|_| DivineData {
            fossil_x: i(&d["fossilXCoordinate"]),
            formatted_highroll_coords: d["formattedHighrollCoords"].as_str().unwrap().to_owned(),
            formatted_safe_coords: d["formattedSafeCoords"].as_str().unwrap().to_owned(),
        }),
        boat_angle: boat.get("boatAngle").map(|a| f(a) as f32),
        boat_state: serde_json::from_value(boat["boatState"].clone()).unwrap(),
        information_messages: info["informationMessages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| MessageData {
                severity: serde_json::from_value(m["severity"].clone()).unwrap(),
                message_type: serde_json::from_value(m["type"].clone()).unwrap(),
                message: m["message"].as_str().unwrap().to_owned(),
            })
            .collect(),
    }
}

#[test]
fn serialisation_is_byte_identical_to_java() {
    use oxeye_services::api::Query;
    let fixture = fixture("queries.json");
    let queries = [
        ("stronghold", Query::Stronghold),
        ("all-advancements", Query::AllAdvancements),
        ("blind", Query::Blind),
        ("divine", Query::Divine),
        ("boat", Query::Boat),
        ("information-messages", Query::InformationMessages),
    ];
    let mut compared = 0;
    for scenario in fixture["scenarios"].as_array().unwrap() {
        for step in scenario["steps"].as_array().unwrap() {
            let responses = &step["responses"];
            let snapshot = snapshot_from_java(responses);
            for (name, query) in queries {
                let expected = responses[name].as_str().unwrap();
                let actual = query.get(&snapshot, VERSION).unwrap();
                assert_eq!(actual, expected, "{} step {} {name}", scenario["id"], step["step"]);
                compared += 1;
            }
        }
    }
    assert!(compared > 3000, "{compared}");
}

#[test]
fn model_driven_responses_match_java() {
    use oxeye_services::api::Query;
    let fixture = fixture("queries.json");
    let queries = [
        ("stronghold", Query::Stronghold),
        ("all-advancements", Query::AllAdvancements),
        ("blind", Query::Blind),
        ("divine", Query::Divine),
        ("boat", Query::Boat),
        ("information-messages", Query::InformationMessages),
    ];
    let (mut compared, mut identical) = (0, 0);
    for scenario in fixture["scenarios"].as_array().unwrap() {
        let mut session = new_session();
        let mut step = 0;
        for op in scenario["ops"].as_array().unwrap() {
            run_op(&mut session, op);
            if op["op"] == "set" {
                continue;
            }
            if let Some(recorded) = scenario["steps"].as_array().unwrap().iter().find(|s| s["step"] == step) {
                let snapshot = ApiSnapshot::from_model(&session.model);
                for (name, query) in queries {
                    let what = format!("{} step {step} {name}", scenario["id"]);
                    let expected = recorded["responses"][name].as_str().unwrap();
                    identical +=
                        usize::from(assert_same_json(&what, &query.get(&snapshot, VERSION).unwrap(), expected));
                    compared += 1;
                }
            }
            step += 1;
        }
    }
    eprintln!("{identical} of {compared} responses are byte-identical, the rest within 1e-9");
    assert!(compared > 3000);
}

#[test]
fn event_streams_match_java() {
    let fixture = fixture("sse.json");
    for scenario in fixture["scenarios"].as_array().unwrap() {
        let id = scenario["id"].as_str().unwrap();
        let query = scenario["query"].as_str().unwrap();
        let mut session = new_session();
        session.update_preferences(|p| p.enable_http_server = true);
        let mut api = service();
        api.sync(&session.model);
        let addr = SocketAddr::from(([127, 0, 0, 1], api.server().unwrap().local_addr().port()));

        let (head, receiver) = subscribe(addr, &format!("/api/v1/{query}/events"));
        assert_eq!(i64::from(head.status), scenario["status"].as_i64().unwrap(), "{id}");
        assert_eq!(head.header("Content-Type"), scenario["content_type"].as_str(), "{id}");
        let mut received = next_events(&receiver, Duration::from_millis(300));
        for op in scenario["ops"].as_array().unwrap() {
            run_op(&mut session, op);
            api.sync(&session.model);
        }
        received.extend(next_events(&receiver, Duration::from_millis(300)));

        let expected: Vec<&str> = scenario["events"].as_array().unwrap().iter().map(|e| e.as_str().unwrap()).collect();
        assert_eq!(received.len(), expected.len(), "{id} {query}: event count\n{received:#?}\n{expected:#?}");
        for (n, (a, e)) in received.iter().zip(&expected).enumerate() {
            assert_same_json(&format!("{id} {query} event {n}"), a, e);
        }
    }
}

// ---- the control endpoints and the configurable port -----------------------------------------------------------------

mod control {
    use std::sync::{Arc, Mutex};

    use oxeye_services::api::ApiCommand;

    use super::*;

    fn send(addr: SocketAddr, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Response {
        let mut stream = TcpStream::connect(addr).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut head = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
        if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("host")) {
            head.push_str("Host: localhost\r\n");
        }
        for (k, v) in headers {
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        write!(stream, "{head}\r\n{body}").unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).unwrap();
        parse_response(&raw, false)
    }

    pub(super) type Received = Arc<Mutex<Vec<ApiCommand>>>;

    pub(super) fn controlled(allow: bool) -> (Harness, ApiService, SocketAddr, Received) {
        let received: Received = Arc::default();
        let sink = received.clone();
        let mut h = Harness::new();
        h.update_preferences(|p| {
            p.enable_http_server = true;
            p.api_allow_control = allow;
        });
        let mut api =
            ApiService::with_port(VERSION, 0).with_control(Arc::new(move |command| sink.lock().unwrap().push(command)));
        api.sync(&h.model);
        let port = api.server().expect("server started").local_addr().port();
        (h, api, SocketAddr::from(([127, 0, 0, 1], port)), received)
    }

    #[test]
    fn control_is_off_by_default_and_changes_nothing() {
        let (_h, _api, addr, received) = controlled(false);
        for (method, path, body) in [
            ("POST", "/api/v1/action/reset", ""),
            ("POST", "/api/v1/action/undo", ""),
            ("POST", "/api/v1/input-keys", r#"["hotkey_reset"]"#),
            ("POST", "/api/v1/input-clipboard", "1 2 3"),
        ] {
            let response = send(addr, method, path, &[], body);
            assert_eq!(response.status, 403, "{method} {path}");
        }
        assert!(received.lock().unwrap().is_empty());
        assert_eq!(get(addr, "/api/v1/ping").status, 200, "queries are unaffected");
    }

    #[test]
    fn actions_run_on_post_when_allowed() {
        use oxeye_core::model::input_data::Hotkey::*;
        let (_h, _api, addr, received) = controlled(true);
        let names = [
            ("reset", Reset),
            ("undo", Undo),
            ("redo", Redo),
            ("increment", Increment),
            ("decrement", Decrement),
            ("toggle-alt-std", AltStd),
            ("toggle-boat", Boat),
            ("toggle-mod360", Mod360),
            ("toggle-lock", Lock),
            ("ignore-last", ToggleIgnoreLastThrow),
            ("keep-last", KeepOnlyMostRecentThrow),
        ];
        for (name, _) in names {
            let response = send(addr, "POST", &format!("/api/v1/action/{name}"), &[], "");
            assert_eq!((response.status, response.text().as_str()), (200, "success"), "{name}");
        }
        let expected: Vec<_> = names.iter().map(|(_, hotkey)| ApiCommand::Hotkey(*hotkey)).collect();
        assert_eq!(*received.lock().unwrap(), expected);
        assert_eq!(send(addr, "POST", "/api/v1/action/explode", &[], "").status, 400);
        assert_eq!(received.lock().unwrap().len(), names.len());
    }

    #[test]
    fn control_endpoints_refuse_other_methods_than_post() {
        for allow in [true, false] {
            let (_h, _api, addr, received) = controlled(allow);
            for (method, path) in [
                ("GET", "/api/v1/action/reset"),
                ("GET", "/api/v1/action/keep-last"),
                ("DELETE", "/api/v1/action/reset"),
                ("PUT", "/api/v1/action/undo"),
                ("GET", "/api/v1/input-keys"),
                ("GET", "/api/v1/input-clipboard"),
            ] {
                let response = send(addr, method, path, &[], "");
                assert_eq!(response.status, 405, "{method} {path}");
                assert_eq!(response.header("Allow"), Some("POST"), "{method} {path}");
            }
            assert!(received.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn verified_run_mode_switches_control_off_but_keeps_the_queries() {
        let (mut h, mut api, addr, received) = controlled(true);
        h.update_preferences(|p| p.verified_run_mode = true);
        api.sync(&h.model);
        for (path, body) in [
            ("/api/v1/action/reset", ""),
            ("/api/v1/input-keys", r#"["hotkey_reset"]"#),
            ("/api/v1/input-clipboard", "1 2 3"),
        ] {
            assert_eq!(send(addr, "POST", path, &[], body).status, 403, "{path}");
        }
        assert!(received.lock().unwrap().is_empty());
        assert_eq!(get(addr, "/api/v1/ping").status, 200);
        assert!(h.model.preferences().api_allow_control, "the stored preference is kept");
        h.update_preferences(|p| p.verified_run_mode = false);
        api.sync(&h.model);
        assert_eq!(send(addr, "POST", "/api/v1/action/reset", &[], "").status, 200);
    }

    #[test]
    fn listening_on_this_computer_only_binds_loopback_and_restarts_the_server() {
        let mut h = Harness::new();
        h.update_preferences(|p| p.enable_http_server = true);
        let mut api = ApiService::with_port(VERSION, 0);
        api.sync(&h.model);
        assert!(api.server().unwrap().local_addr().ip().is_unspecified(), "all interfaces by default, like Java");
        h.update_preferences(|p| p.api_local_only = true);
        api.sync(&h.model);
        let addr = api.server().expect("restarted").local_addr();
        assert!(addr.ip().is_loopback());
        assert_eq!(get(addr, "/api/v1/ping").status, 200);
    }

    #[test]
    fn requests_that_look_like_a_web_page_or_rebinding_are_refused() {
        let (_h, _api, addr, received) = controlled(true);
        for headers in [
            vec![("Origin", "https://evil.example")],
            vec![("Sec-Fetch-Site", "cross-site")],
            vec![("Host", "evil.example:52533")],
        ] {
            let response = send(addr, "POST", "/api/v1/action/reset", &headers, "");
            assert_eq!(response.status, 403, "{headers:?}");
        }
        let response = send(addr, "POST", "/api/v1/action/reset", &[("Host", "127.0.0.1:52533")], "");
        assert_eq!(response.status, 200);
        assert_eq!(received.lock().unwrap().len(), 1);
    }

    #[test]
    fn input_keys_and_clipboard_follow_upstreams_input_api() {
        use oxeye_core::model::input_data::Hotkey;
        let (_h, _api, addr, received) = controlled(true);
        let keys = r#"[["hotkey_increment", 3], "hotkey_reset"]"#;
        assert_eq!(send(addr, "POST", "/api/v1/input-keys", &[], keys).text(), "success");
        assert_eq!(send(addr, "POST", "/api/v1/input-keys", &[], r#"["hotkey_nope"]"#).status, 400);
        assert_eq!(send(addr, "GET", "/api/v1/input-keys", &[], "").status, 405);
        let clipboard = "/execute in minecraft:overworld run tp @s 1 2 3 4 5";
        assert_eq!(send(addr, "POST", "/api/v1/input-clipboard", &[], clipboard).text(), "copied");
        let received = received.lock().unwrap();
        assert_eq!(
            *received,
            vec![
                ApiCommand::Hotkey(Hotkey::Increment),
                ApiCommand::Hotkey(Hotkey::Increment),
                ApiCommand::Hotkey(Hotkey::Increment),
                ApiCommand::Hotkey(Hotkey::Reset),
                ApiCommand::Clipboard(clipboard.to_owned()),
            ]
        );
    }

    #[test]
    fn switching_control_off_takes_effect_without_a_restart() {
        let (mut h, mut api, addr, received) = controlled(true);
        assert_eq!(send(addr, "POST", "/api/v1/action/reset", &[], "").status, 200);
        h.update_preferences(|p| p.api_allow_control = false);
        api.sync(&h.model);
        assert_eq!(send(addr, "POST", "/api/v1/action/reset", &[], "").status, 403);
        assert_eq!(received.lock().unwrap().len(), 1);
    }

    fn free_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    #[test]
    fn changing_the_port_restarts_the_server() {
        let (first, second) = (free_port(), free_port());
        assert_ne!(first, second);
        let mut h = Harness::new();
        h.update_preferences(|p| {
            p.enable_http_server = true;
            p.http_port = i32::from(first);
        });
        let mut api = ApiService::new(VERSION);
        api.sync(&h.model);
        assert_eq!(get(SocketAddr::from(([127, 0, 0, 1], first)), "/api/v1/ping").status, 200);

        h.update_preferences(|p| p.http_port = i32::from(second));
        api.sync(&h.model);
        assert_eq!(get(SocketAddr::from(([127, 0, 0, 1], second)), "/api/v1/ping").status, 200);
        assert!(TcpStream::connect(SocketAddr::from(([127, 0, 0, 1], first))).is_err(), "the old port is closed");
    }

    #[test]
    fn a_taken_configured_port_is_reported_with_its_number_and_fixed_by_choosing_another() {
        let taken = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let port = taken.local_addr().unwrap().port();
        let mut h = Harness::new();
        h.update_preferences(|p| {
            p.enable_http_server = true;
            p.http_port = i32::from(port);
        });
        let mut api = ApiService::new(VERSION);
        api.sync(&h.model);
        assert!(!api.is_running());
        assert_eq!(api.error().map(|e| e.port), Some(port));

        let free = free_port();
        h.update_preferences(|p| p.http_port = i32::from(free));
        api.sync(&h.model);
        assert!(api.is_running());
        assert!(api.error().is_none());
    }
}

mod robustness {
    use super::*;

    fn ping_answers(addr: SocketAddr) -> bool {
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let mut stream = TcpStream::connect(addr).unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            write!(stream, "GET /api/v1/ping HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").unwrap();
            let mut raw = Vec::new();
            let _ = stream.read_to_end(&mut raw);
            let _ = sender.send(raw.starts_with(b"HTTP/1.1 200"));
        });
        receiver.recv_timeout(Duration::from_secs(4)).unwrap_or(false)
    }

    fn stops_in_time(api: ApiService) -> bool {
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            drop(api);
            let _ = sender.send(());
        });
        receiver.recv_timeout(Duration::from_secs(5)).is_ok()
    }

    /// Sends the head of a request that announces a body and never delivers it.
    fn stall(addr: SocketAddr, method: &str, path: &str, body_header: &str) -> TcpStream {
        let mut stream = TcpStream::connect(addr).unwrap();
        write!(stream, "{method} {path} HTTP/1.1\r\nHost: localhost\r\n{body_header}\r\n\r\n").unwrap();
        thread::sleep(Duration::from_millis(200));
        stream
    }

    #[test]
    fn a_stalled_body_on_a_query_does_not_block_other_requests_or_shutdown() {
        for body_header in ["Content-Length: 5000", "Transfer-Encoding: chunked"] {
            let (_h, api, addr) = serving(Harness::new());
            let _stalled = stall(addr, "GET", "/api/v1/ping", body_header);
            assert!(ping_answers(addr), "{body_header}");
            assert!(stops_in_time(api), "{body_header}: shutdown hangs");
        }
    }

    #[test]
    fn a_stalled_body_on_a_control_request_does_not_block_other_requests_or_shutdown() {
        let (_h, api, addr, _received) = super::control::controlled(true);
        let _stalled = stall(addr, "POST", "/api/v1/input-clipboard", "Content-Length: 5000");
        assert!(ping_answers(addr));
        assert!(stops_in_time(api), "shutdown hangs");
    }

    #[test]
    fn an_idle_connection_does_not_block_shutdown() {
        let (_h, api, addr) = serving(Harness::new());
        let _idle = TcpStream::connect(addr).unwrap();
        assert!(stops_in_time(api), "shutdown hangs");
        assert!(TcpStream::connect(addr).is_err(), "the port is closed");
    }
}
