use std::time::Instant;

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use oxeye_core::calibration::ViewClass;
use oxeye_core::endereye::DetectedGameView;
use oxeye_core::preferences::AngleAdjustmentType;
use oxeye_input::parse_clipboard;
use oxeye_services::i18n::I18n;
use oxeye_services::theme::ThemeRegistry;

use super::preflight::Detection;
use super::*;
use crate::input::GameViewReading;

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

const TALL: DetectedGameView = DetectedGameView { height: Some(16384.0), fov: Some(30.0) };
const NORMAL: DetectedGameView = DetectedGameView { height: Some(1080.0), fov: Some(70.0) };
/// The game window during Toolscreen's EyeZoom.
const EYEZOOM: DetectedGameView = DetectedGameView { height: Some(1080.0), fov: Some(30.0) };
const STRONGHOLD: (f64, f64) = (92.0 * 16.0 + 8.0, -13.0 * 16.0 + 8.0);

fn f3c(x: f64, z: f64, angle: f64) -> ClipboardInput {
    let text = format!("/execute in minecraft:overworld run tp @s {x:.2} 251.00 {z:.2} {angle:.2} -31.20");
    parse_clipboard(&text).unwrap()
}

fn input(x: f64, z: f64, angle: f64, preferences: &Preferences, view: DetectedGameView) -> CalibrationInput {
    CalibrationInput::Clipboard(f3c(x, z, angle), Box::new(preferences.clone()), view)
}

fn toward_stronghold(x: f64, z: f64) -> f64 {
    -180.0 / std::f64::consts::PI * f64::atan2(STRONGHOLD.0 - x, STRONGHOLD.1 - z)
}

/// The coordinates and angle of the last `tp @p x 251 z angle theta` the calibrator typed.
fn last_teleport(commands: &[String]) -> (f64, f64, f64) {
    let command = commands.iter().rev().find(|c| c.starts_with("tp @p") && c.contains(" 251 ")).unwrap();
    let parts: Vec<f64> = command.split(' ').skip(2).filter_map(|p| p.parse().ok()).collect();
    (parts[0], parts[2], parts[3])
}

fn validated(method: CalibrationMethod) -> SessionConfig {
    SessionConfig {
        method,
        manual: false,
        validation: Some(ThrowValidation {
            max_abs_error: method.implausible_error_degrees(),
            expected_view: method.expected_view(),
            display_height: Some(1080.0),
            configured_tall_height: 16384.0,
        }),
    }
}

fn started(config: SessionConfig) -> (CalibrationSession, Sender<CalibrationInput>, Recorder) {
    let recorder = Recorder::default();
    let (session, sender) =
        CalibrationSession::start(config, &Preferences::default(), Ok(Box::new(recorder.clone())), Box::new(|| {}));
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

/// Deterministic noise in [-amplitude, amplitude].
fn noise(i: usize, amplitude: f64) -> f64 {
    let x = ((i as f64 + 1.0) * 12.9898).sin() * 43758.5453;
    (x - x.floor() - 0.5) * 2.0 * amplitude
}

/// Sends honest throws from wherever the calibrator teleports until `throws` are measured.
fn measure(sender: &Sender<CalibrationInput>, recorder: &Recorder, session: &CalibrationSession, throws: usize) {
    let preferences = Preferences::default();
    let mut i = session.snapshot().throws.len();
    while session.snapshot().throws.len() < throws {
        let typed = recorder.commands().len();
        let (x, z, _) = last_teleport(&recorder.commands());
        sender.send(input(x, z, toward_stronghold(x, z) + noise(i, 0.02), &preferences, TALL)).unwrap();
        recorder.wait_for_commands(typed + 3);
        i += 1;
    }
}

#[test]
fn the_histogram_spans_the_largest_rounded_error() {
    let (counts, max) = histogram(&[0.003, -0.0123, 0.0]);
    assert_eq!(max, 0.02);
    assert_eq!((counts[2], counts[5], counts[6]), (1, 1, 1));
    assert_eq!(histogram(&[]).1, 0.001);
}

#[test]
fn the_first_measurement_sets_up_the_world() {
    let (session, sender, recorder) = started(validated(CalibrationMethod::Normal));
    sender.send(input(10.0, 10.0, 12.0, &Preferences::default(), NORMAL)).unwrap();
    let commands = recorder.wait_for_commands(5);
    assert_eq!(&commands[..2], ["clear", "give @p minecraft:ender_eye"]);
    assert_eq!(last_teleport(&commands).0, 0.5);
    let snapshot = wait_until(&session, |s| s.ready_to_calibrate);
    assert_eq!(snapshot.stage(), 1);
    assert!(snapshot.throws.is_empty());
}

#[test]
fn measuring_until_the_stronghold_is_found_lists_an_error_per_throw() {
    let (session, sender, recorder) = started(validated(CalibrationMethod::Zoomed));
    sender.send(input(0.0, 0.0, 0.0, &Preferences::default(), TALL)).unwrap();
    recorder.wait_for_commands(5);
    measure(&sender, &recorder, &session, 12);
    let snapshot = wait_until(&session, |s| s.stronghold_determined && s.throws.len() == 12);
    assert_eq!(snapshot.stage(), 2);
    assert_eq!(snapshot.errors.len(), 12);
    assert_eq!(snapshot.ids, (0..12).collect::<Vec<u64>>());
    assert!(snapshot.errors.iter().all(|e| e.abs() < 0.05), "{:?}", snapshot.errors);
}

#[test]
fn zoomed_throws_in_a_window_that_keeps_its_size_are_accepted() {
    let preferences = Preferences::default();
    let (session, sender, recorder) = started(validated(CalibrationMethod::Zoomed));
    sender.send(input(0.0, 0.0, 0.0, &preferences, NORMAL)).unwrap();
    let (x, z, _) = last_teleport(&recorder.wait_for_commands(5));
    sender.send(input(x, z, toward_stronghold(x, z), &preferences, NORMAL)).unwrap();
    let snapshot = wait_until(&session, |s| s.throws.len() == 1);
    assert_eq!(snapshot.last_rejection, None);
}

#[test]
fn rejected_throws_are_explained_and_not_counted() {
    let preferences = Preferences::default();
    let (session, sender, recorder) = started(validated(CalibrationMethod::Normal));
    sender.send(input(0.0, 0.0, 0.0, &preferences, NORMAL)).unwrap();
    recorder.wait_for_commands(5);
    sender.send(input(30.0, 30.0, 5.0, &preferences, NORMAL)).unwrap();
    let commands = recorder.wait_for_commands(9);
    assert!(commands[5].starts_with("say Ignoring last throw because you moved"), "{commands:?}");
    let snapshot = wait_until(&session, |s| s.last_rejection.is_some());
    assert!(matches!(snapshot.last_rejection, Some(ThrowRejection::Moved { .. })));

    let (x, z, _) = last_teleport(&commands);
    sender.send(input(x, z, toward_stronghold(x, z), &preferences, TALL)).unwrap();
    recorder.wait_for_commands(13);
    let snapshot = wait_until(&session, |s| s.rejections.len() == 2);
    assert_eq!(
        snapshot.last_rejection,
        Some(ThrowRejection::WrongView { height: 16384.0, expected: ViewClass::Normal })
    );
    assert!(snapshot.throws.is_empty());

    sender.send(input(x, z, toward_stronghold(x, z), &preferences, NORMAL)).unwrap();
    let snapshot = wait_until(&session, |s| s.throws.len() == 1);
    assert_eq!(snapshot.last_rejection, None);
}

#[test]
fn a_removed_throw_is_measured_again() {
    let (session, sender, recorder) = started(validated(CalibrationMethod::Zoomed));
    sender.send(input(0.0, 0.0, 0.0, &Preferences::default(), TALL)).unwrap();
    recorder.wait_for_commands(5);
    measure(&sender, &recorder, &session, 3);
    let before = recorder.commands().len();
    session.remove_throw(1, &Preferences::default());
    let snapshot = wait_until(&session, |s| s.throws.len() == 2);
    assert_eq!(snapshot.ids, [0, 2]);
    assert_eq!(recorder.commands().len(), before, "the click left Minecraft, so nothing may be typed");
    sender.send(CalibrationInput::Increment(Box::default())).unwrap();
    measure(&sender, &recorder, &session, 3);
    assert!(session.snapshot().throws.iter().all(|t| t.correction_increments == 0));
    assert_eq!(session.snapshot().ids, [0, 2, 3]);
}

#[test]
fn a_missing_typer_is_reported() {
    let (session, _sender) = CalibrationSession::start(
        validated(CalibrationMethod::Normal),
        &Preferences::default(),
        Err("no permission".into()),
        Box::new(|| {}),
    );
    let snapshot = wait_until(&session, |s| s.typing_error.is_some());
    assert_eq!(snapshot.typing_error.as_deref(), Some("no permission"));
}

// ---- the wizard ----

struct WizardState {
    wizard: CalibrationWizard,
    outcome: WizardOutcome,
}

fn eyezoom_detection() -> Detection {
    Detection {
        reading: GameViewReading { view: TALL, exact: true, mouse_sensitivity: None, ..Default::default() },
        display_height: Some(1080.0),
        boat_angle_registered: false,
    }
}

fn wizard_harness<'a>(
    preferences: &'a Preferences,
    detection: Detection,
    i18n: &'a I18n,
    themes: &'a ThemeRegistry,
) -> Harness<'a, WizardState> {
    let state = WizardState { wizard: CalibrationWizard::new(false), outcome: WizardOutcome::Open };
    Harness::builder().with_size(egui::vec2(820.0, 1000.0)).build_ui_state(
        move |ui, state: &mut WizardState| {
            let env = WizardEnv { i18n, theme: themes.get(1), preferences, detection };
            let outcome = state.wizard.show(ui, &env);
            if outcome != WizardOutcome::Open {
                state.outcome = outcome;
            }
        },
        state,
    )
}

#[test]
fn the_wizard_walks_from_detection_to_a_saved_sigma() {
    let preferences = Preferences { angle_adjustment_type: AngleAdjustmentType::Tall, ..Default::default() };
    let (i18n, themes) = (I18n::english(), ThemeRegistry::load("", ""));
    let mut harness = wizard_harness(&preferences, eyezoom_detection(), &i18n, &themes);
    harness.run();
    harness.get_by_label("Detected: game window height 16384 px, so zoomed measuring.");
    assert_eq!(harness.state().wizard.method(), CalibrationMethod::Zoomed);
    harness.get_by_label("The result will be saved as: Standard deviation (zoomed)");
    harness.get_by_label("Next").click();
    harness.run();
    assert_eq!(harness.state().wizard.step(), WizardStep::Checklist);
    harness.get_by_label("Start measuring").click();
    harness.run();
    assert_eq!(harness.state().outcome, WizardOutcome::StartMeasuring);

    let recorder = Recorder::default();
    let sender =
        harness.state_mut().wizard.start_session(&preferences, Ok(Box::new(recorder.clone())), Box::new(|| {}));
    harness.state_mut().outcome = WizardOutcome::Open;
    sender.send(input(0.0, 0.0, 0.0, &preferences, TALL)).unwrap();
    recorder.wait_for_commands(5);
    let (x, z, _) = last_teleport(&recorder.commands());
    sender.send(input(x + 5.0, z, toward_stronghold(x, z), &preferences, TALL)).unwrap();
    recorder.wait_for_commands(9);
    let session = |h: &Harness<WizardState>| h.state().wizard.session().unwrap().snapshot();
    let start = Instant::now();
    while session(&harness).last_rejection.is_none() {
        assert!(start.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.run();
    harness.get_by_label_contains("Last throw rejected: you moved");

    sender.send(input(x + 87.45, z, toward_stronghold(x, z), &preferences, TALL)).unwrap();
    let start = Instant::now();
    while session(&harness).rejections.len() < 2 {
        assert!(start.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.run();
    harness.get_by_label_contains("so the teleport probably failed");
    recorder.wait_for_commands(13);

    measure(&sender, &recorder, harness.state().wizard.session().unwrap(), 10);
    harness.run();
    harness.get_by_label("About 14 more throws needed");
    harness.get_by_label("Review").click();
    harness.run();
    assert_eq!(harness.state().wizard.step(), WizardStep::Review);
    harness.get_by_label("About 14 more throws are needed before saving.");
    harness.get_by_label("Back to measuring").click();
    harness.run();

    measure(&sender, &recorder, harness.state().wizard.session().unwrap(), 30);
    harness.run();
    harness.get_by_label("Undo last throw").click();
    harness.run();
    let start = Instant::now();
    while session(&harness).throws.len() != 29 {
        assert!(start.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.run();
    harness.get_by_label("Review").click();
    harness.run();
    harness.get_by_label("Save").click();
    harness.run();
    let WizardOutcome::Save(request) = harness.state().outcome.clone() else {
        panic!("not saved: {:?}", harness.state().outcome);
    };
    assert_eq!(request.target, oxeye_core::calibration::SigmaTarget::SigmaZoomed);
    assert!((0.003..0.03).contains(&request.sigma), "{}", request.sigma);
    assert!(request.record.ci_lower < request.sigma && request.sigma < request.record.ci_upper);
    assert_eq!(request.record.method, "zoomed");
    assert!(request.record.throws >= 24);
    drop(harness);
}

#[test]
fn the_checklist_blocks_a_wrong_setup_until_overridden() {
    let preferences = Preferences::default();
    let (i18n, themes) = (I18n::english(), ThemeRegistry::load("", ""));
    let mut harness = wizard_harness(&preferences, eyezoom_detection(), &i18n, &themes);
    harness.run();
    harness.get_by_label("Next").click();
    harness.run();
    harness.get_by_label("Start measuring").click();
    harness.run();
    assert_eq!(harness.state().outcome, WizardOutcome::Open, "the adjustment type is not tall");
    harness.get_by_label("Continue anyway (the result will probably be wrong)").click();
    harness.run();
    harness.get_by_label("Start measuring").click();
    harness.run();
    assert_eq!(harness.state().outcome, WizardOutcome::StartMeasuring);
}

#[test]
fn the_method_can_be_changed_and_selects_the_boat_sigma() {
    let preferences = Preferences::default();
    let (i18n, themes) = (I18n::english(), ThemeRegistry::load("", ""));
    let mut harness = wizard_harness(&preferences, eyezoom_detection(), &i18n, &themes);
    harness.run();
    harness.get_by_label("Boat eye").click();
    harness.run();
    assert_eq!(harness.state().wizard.method(), CalibrationMethod::Boat);
    harness.get_by_label("The result will be saved as: Standard deviation for boat throws");
}

#[test]
fn pixel_corrections_change_the_last_throw_but_never_one_before_a_rejected_throw() {
    let preferences = Preferences { angle_adjustment_type: AngleAdjustmentType::Tall, ..Default::default() };
    let increment = || CalibrationInput::Increment(Box::new(preferences.clone()));
    let (session, sender, recorder) = started(validated(CalibrationMethod::Zoomed));
    sender.send(input(0.0, 0.0, 0.0, &preferences, EYEZOOM)).unwrap();
    let (x, z, _) = last_teleport(&recorder.wait_for_commands(5));
    sender.send(input(x, z, toward_stronghold(x, z), &preferences, EYEZOOM)).unwrap();
    sender.send(increment()).unwrap();
    sender.send(increment()).unwrap();
    let corrected = wait_until(&session, |s| s.throws.first().is_some_and(|t| t.correction_increments == 2));
    assert!((corrected.throws[0].correction - 0.0044).abs() < 0.0001, "{}", corrected.throws[0].correction);

    sender.send(input(x + 5000.0, z, 0.0, &preferences, EYEZOOM)).unwrap();
    sender.send(increment()).unwrap();
    let (x, z, _) = last_teleport(&recorder.wait_for_commands(12));
    sender.send(input(x, z, toward_stronghold(x, z), &preferences, EYEZOOM)).unwrap();
    let snapshot = wait_until(&session, |s| s.throws.len() == 2);
    assert_eq!(snapshot.throws[0].correction_increments, 2);
}
