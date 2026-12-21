//! The calibration dialog end to end with fake clipboard input and a typer that records instead of typing.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use oxeye_app::calibration::history::CalibrationRecord;
use oxeye_app::calibration::{KeyTyper, SaveRequest, WizardOutcome, WizardStep};
use oxeye_app::core::Core;
use oxeye_app::input::lock;
use oxeye_app::windows::ChildWindows;
use oxeye_core::calibration::SigmaTarget;
use oxeye_core::model::datastate::calibrator::CalibratorStep;
use oxeye_core::preferences::Preferences;
use oxeye_input::parse_clipboard;
use oxeye_platform::savestate::SaveStateFile;

struct Recorder(Arc<Mutex<Vec<String>>>);

impl KeyTyper for Recorder {
    fn perform(&mut self, step: &CalibratorStep) -> Result<(), String> {
        if let CalibratorStep::Command(command) = step {
            self.0.lock().unwrap().push(command.clone());
        }
        Ok(())
    }
}

fn wait_for(commands: &Arc<Mutex<Vec<String>>>, count: usize) -> Vec<String> {
    let start = Instant::now();
    loop {
        let typed = commands.lock().unwrap().clone();
        if typed.len() >= count {
            return typed;
        }
        assert!(start.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn calibrating_saves_the_result_and_gives_the_clipboard_back() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(Preferences::default(), None, SaveStateFile::at(dir.path().join("s.json")), Box::new(|| {}));
    let core = Arc::new(Mutex::new(core));
    let typed = Arc::new(Mutex::new(Vec::new()));
    let mut windows = ChildWindows::new(core.clone());
    let factory_typed = typed.clone();
    windows.set_typer_factory(Box::new(move |_| Ok(Box::new(Recorder(factory_typed.clone())) as Box<dyn KeyTyper>)));
    windows.open_calibration(&egui::Context::default(), false);
    assert!(lock(&core).is_calibrating());

    let stronghold = (92.0 * 16.0 + 8.0, -13.0 * 16.0 + 8.0);
    let f3c = |x: f64, z: f64, angle: f64| {
        let text = format!("/execute in minecraft:overworld run tp @s {x:.2} 251.00 {z:.2} {angle:.2} -31.20");
        parse_clipboard(&text).unwrap()
    };
    lock(&core).on_clipboard(f3c(5.0, 5.0, 0.0));
    assert!(lock(&core).model().throws().is_empty(), "inputs before measuring are dropped");
    assert!(typed.lock().unwrap().is_empty());

    windows.handle_calibration(WizardOutcome::StartMeasuring, false, Box::new(|| {}));
    assert_eq!(windows.calibration.as_ref().unwrap().step(), WizardStep::Measure);
    lock(&core).on_clipboard(f3c(0.0, 0.0, 0.0));
    let mut count = wait_for(&typed, 5).len();
    for i in 0..25 {
        let last = typed.lock().unwrap().iter().rev().find(|c| c.contains(" 251 ")).cloned().unwrap();
        let numbers: Vec<f64> = last.split(' ').skip(2).filter_map(|p| p.parse().ok()).collect();
        let (x, z) = (numbers[0], numbers[2]);
        let toward = -180.0 / std::f64::consts::PI * f64::atan2(stronghold.0 - x, stronghold.1 - z);
        lock(&core).on_clipboard(f3c(x, z, toward + if i % 2 == 0 { 0.02 } else { -0.015 }));
        count = wait_for(&typed, count + 3).len();
        let snapshot = windows.calibration.as_ref().unwrap().session().unwrap().snapshot();
        if snapshot.stronghold_determined {
            break;
        }
    }
    assert!(lock(&core).model().throws().is_empty(), "the calibration inputs must not reach the model");
    assert!(windows.calibration.as_ref().unwrap().session().unwrap().snapshot().stronghold_determined);

    let record = CalibrationRecord {
        previous_sigma: None,
        previous_crosshair_correction: None,
        timestamp: 0,
        method: "normal".into(),
        manual: false,
        target: "sigma".into(),
        sigma: 0.05,
        throws: 24,
        ci_lower: 0.045,
        ci_upper: 0.056,
        crosshair_correction: Some(-0.01),
    };
    let request = SaveRequest { target: SigmaTarget::Sigma, sigma: 0.05, crosshair_correction: Some(-0.01), record };
    windows.handle_calibration(WizardOutcome::Save(request), false, Box::new(|| {}));
    assert!(windows.calibration.is_none());
    let mut core = lock(&core);
    assert!(!core.is_calibrating());
    assert_eq!(core.model().preferences().sigma, 0.05);
    assert_eq!(core.model().preferences().crosshair_correction, -0.01);
    assert_eq!(core.calibration_history().last_for(SigmaTarget::Sigma).unwrap().throws, 24);
    core.on_clipboard(f3c(1477.68, -211.29, -103.76));
    assert_eq!(core.model().throws().len(), 1);
}
