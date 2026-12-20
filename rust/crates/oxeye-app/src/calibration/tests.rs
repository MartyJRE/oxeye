use std::time::Instant;

use egui_kittest::kittest::Queryable;
use oxeye_input::parse_clipboard;

use super::*;

#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<CalibratorStep>>>);

impl KeyTyper for Recorder {
    fn perform(&mut self, step: &CalibratorStep) -> Result<(), String> {
        self.0.lock().unwrap().push(step.clone());
        Ok(())
    }
}

impl Recorder {
    fn commands(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|s| if let CalibratorStep::Command(c) = s { Some(c.clone()) } else { None })
            .collect()
    }

    fn wait_for_commands(&self, count: usize) -> Vec<String> {
        let start = Instant::now();
        while self.commands().len() < count {
            assert!(start.elapsed() < Duration::from_secs(60), "the calibrator did not type {count} commands");
            std::thread::sleep(Duration::from_millis(2));
        }
        self.commands()
    }
}

fn f3c(x: f64, z: f64, angle: f64) -> ClipboardInput {
    let text = format!("/execute in minecraft:overworld run tp @s {x:.2} 251.00 {z:.2} {angle:.2} -31.20");
    parse_clipboard(&text).unwrap()
}

fn input(x: f64, z: f64, angle: f64, preferences: &Preferences) -> CalibrationInput {
    CalibrationInput::Clipboard(f3c(x, z, angle), Box::new(preferences.clone()))
}

/// The coordinates and angle of the last `tp @p x 251 z angle theta` the calibrator typed.
fn last_teleport(commands: &[String]) -> (f64, f64, f64) {
    let command = commands.iter().rev().find(|c| c.starts_with("tp @p") && c.contains(" 251 ")).unwrap();
    let parts: Vec<f64> = command.split(' ').skip(2).filter_map(|p| p.parse().ok()).collect();
    (parts[0], parts[2], parts[3])
}

fn started(preferences: &Preferences, manual: bool) -> (CalibrationSession, Sender<CalibrationInput>, Recorder) {
    let recorder = Recorder::default();
    let (session, sender) =
        CalibrationSession::start(preferences, manual, Ok(Box::new(recorder.clone())), Box::new(|| {}));
    (session, sender, recorder)
}

fn wait_until(session: &CalibrationSession, ready: impl Fn(&CalibrationSnapshot) -> bool) -> CalibrationSnapshot {
    let start = Instant::now();
    loop {
        let snapshot = session.snapshot();
        if ready(&snapshot) {
            return snapshot;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn chi_squared_quantiles_match_known_values() {
    assert!((chi_squared_quantile(0.9, 10.0) - 15.98718).abs() < 1e-4);
    assert!((chi_squared_quantile(0.5, 1.0) - 0.45494).abs() < 1e-4);
    assert!((chi_squared_quantile(0.875, 2.0) - 4.158883).abs() < 1e-5);
    assert!((chi_squared_quantile(0.125, 2.0) - 0.267063).abs() < 1e-5);
}

#[test]
fn the_confidence_interval_brackets_the_sample_std() {
    let (lower, upper) = confidence_interval(0.05, 10).unwrap();
    assert!(lower < 0.05 && 0.05 < upper);
    assert!(confidence_interval(0.05, 1).is_none());
}

#[test]
fn the_histogram_spans_the_largest_rounded_error() {
    let (counts, max) = histogram(&[0.003, -0.0123, 0.0]);
    assert_eq!(max, 0.02);
    assert_eq!((counts[2], counts[5], counts[6]), (1, 1, 1));
    assert_eq!(histogram(&[]).1, 0.001);
}

#[test]
fn the_measured_std_goes_to_the_matching_preference() {
    let boat = Preferences { use_precise_angle: true, ..Default::default() };
    assert_eq!(CalibrationKind::of(&boat, true), CalibrationKind::Boat);
    assert_eq!(CalibrationKind::of(&Preferences::default(), true), CalibrationKind::Manual);
    let mut preferences = Preferences::default();
    CalibrationKind::Manual.apply(&mut preferences, 0.0123);
    CalibrationKind::Boat.apply(&mut preferences, 0.0004);
    CalibrationKind::Normal.apply(&mut preferences, 0.07);
    assert_eq!((preferences.sigma_manual, preferences.sigma_boat, preferences.sigma), (0.0123, 0.0004, 0.07));
}

#[test]
fn the_first_measurement_sets_up_the_world() {
    let preferences = Preferences::default();
    let (session, sender, recorder) = started(&preferences, false);
    sender.send(input(10.0, 10.0, 12.0, &preferences)).unwrap();
    let commands = recorder.wait_for_commands(5);
    assert_eq!(&commands[..2], ["clear", "give @p minecraft:ender_eye"]);
    assert_eq!(last_teleport(&commands).0, 0.5);
    let snapshot = wait_until(&session, |s| s.ready_to_calibrate);
    assert_eq!(snapshot.stage(), 1);
    assert!(snapshot.throws.is_empty());
}

#[test]
fn measuring_until_the_stronghold_is_found_gives_a_small_std() {
    let preferences = Preferences::default();
    let (session, sender, recorder) = started(&preferences, false);
    let stronghold = (92.0 * 16.0 + 8.0, -13.0 * 16.0 + 8.0);
    sender.send(input(0.0, 0.0, 0.0, &preferences)).unwrap();
    let mut typed = recorder.wait_for_commands(5).len();
    for i in 0..25 {
        let (x, z, _) = last_teleport(&recorder.commands());
        let toward = -180.0 / std::f64::consts::PI * f64::atan2(stronghold.0 - x, stronghold.1 - z);
        let noise = if i % 2 == 0 { 0.02 } else { -0.015 };
        sender.send(input(x, z, toward + noise, &preferences)).unwrap();
        typed = recorder.wait_for_commands(typed + 3).len();
        let snapshot = session.snapshot();
        if snapshot.stronghold_determined {
            break;
        }
    }
    let snapshot = wait_until(&session, |s| s.stronghold_determined);
    assert_eq!(snapshot.stage(), 2);
    assert!(snapshot.std > 0.0 && snapshot.std < 0.1, "{}", snapshot.std);
    assert_eq!(snapshot.errors.len(), snapshot.throws.len());
}

#[test]
fn moving_after_the_teleport_is_called_out() {
    let preferences = Preferences::default();
    let (session, sender, recorder) = started(&preferences, false);
    sender.send(input(0.0, 0.0, 0.0, &preferences)).unwrap();
    recorder.wait_for_commands(5);
    sender.send(input(30.0, 30.0, 5.0, &preferences)).unwrap();
    let commands = recorder.wait_for_commands(8);
    assert!(commands[5].starts_with("say Ignoring last throw"), "{commands:?}");
    assert!(session.snapshot().throws.is_empty());
}

#[test]
fn the_dialog_applies_the_std_on_done() {
    let preferences = Preferences::default();
    let (session, _sender, _recorder) = started(&preferences, false);
    let i18n = I18n::english();
    let themes = oxeye_services::theme::ThemeRegistry::load("", "");
    let mut outcome = CalibrationOutcome::Open;
    let mut harness = egui_kittest::Harness::new_ui(|ui| {
        let shown = session.show(ui, &i18n, themes.get(1), &preferences).0;
        if shown != CalibrationOutcome::Open {
            outcome = shown;
        }
    });
    harness.run();
    harness.get_by_label("Done").click();
    harness.run();
    drop(harness);
    assert_eq!(outcome, CalibrationOutcome::Done);
}

#[test]
fn errors_are_listed_per_throw() {
    let i18n = I18n::english();
    let throw = EnderEyeThrow::new(0.0, 0.0, -103.76, -31.0, 0.01, 1, oxeye_core::endereye::EnderEyeThrowType::Normal);
    let snapshot = CalibrationSnapshot {
        stronghold_determined: true,
        errors: vec![0.0123],
        throws: vec![throw],
        ..Default::default()
    };
    let text = error_text(&snapshot, AngleAdjustmentDisplayType::AngleChange, &i18n);
    assert_eq!(text, "Angle: -103.760 +0.010\nError: 0.0123\n");
    let text = error_text(&snapshot, AngleAdjustmentDisplayType::Increments, &i18n);
    assert_eq!(text, "Angle: -103.760 +1\nError: 0.0123\n");
}

#[test]
fn a_missing_typer_is_reported() {
    let preferences = Preferences::default();
    let (session, _sender) =
        CalibrationSession::start(&preferences, false, Err("no permission".into()), Box::new(|| {}));
    let snapshot = wait_until(&session, |s| s.typing_error.is_some());
    assert_eq!(snapshot.typing_error.as_deref(), Some("no permission"));
}
