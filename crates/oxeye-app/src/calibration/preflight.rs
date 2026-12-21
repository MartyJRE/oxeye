//! The method preselection and the checklist run before measuring: settings that don't match how the player
//! measures make every throw wrong in the same way, which no amount of throws averages out.

use oxeye_core::calibration::{classify_game_height, CalibrationMethod, ViewClass, FALLBACK_TALL_HEIGHT};
use oxeye_core::preferences::{AngleAdjustmentType, Preferences};

use crate::input::{CommandBinding, GameViewReading};
use crate::widgets::format_number;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckLevel {
    Ok,
    Warn,
    Fail,
}

/// One checklist line: an i18n key and its `%s` arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub level: CheckLevel,
    pub key: &'static str,
    pub args: Vec<String>,
}

fn check(level: CheckLevel, key: &'static str, args: &[String]) -> Check {
    Check { level, key, args: args.to_vec() }
}

/// What the wizard knows about the game at the moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Detection {
    pub reading: GameViewReading,
    /// The display height in physical pixels, if known.
    pub display_height: Option<f64>,
    pub boat_angle_registered: bool,
}

impl Detection {
    pub fn view_class(&self, preferences: &Preferences) -> ViewClass {
        classify_game_height(self.reading.view.height, self.display_height, f64::from(preferences.resolution_height))
    }
}

fn px(value: f64) -> String {
    format_number(value, 0)
}

fn decimal(value: f64) -> String {
    format_number(value, 6)
}

/// The method the detection suggests, with the reason to show.
pub fn suggest_method(preferences: &Preferences, detection: &Detection) -> (CalibrationMethod, Check) {
    if preferences.use_precise_angle {
        let key = if detection.boat_angle_registered {
            "calibrator.detected.boat_angle"
        } else {
            "calibrator.detected.boat_mode"
        };
        return (CalibrationMethod::Boat, check(CheckLevel::Ok, key, &[]));
    }
    let height = detection.reading.view.height.unwrap_or(0.0);
    let tall_adjustment = preferences.angle_adjustment_type == AngleAdjustmentType::Tall;
    match detection.view_class(preferences) {
        // The window can't tell with tools that keep its size, such as Toolscreen's EyeZoom, but the settings can.
        ViewClass::Normal | ViewClass::Unknown if tall_adjustment => {
            (CalibrationMethod::Zoomed, check(CheckLevel::Ok, "calibrator.detected.tall_adjustment", &[]))
        }
        ViewClass::Tall => {
            (CalibrationMethod::Zoomed, check(CheckLevel::Ok, "calibrator.detected.tall", &[px(height)]))
        }
        ViewClass::Normal => {
            (CalibrationMethod::Normal, check(CheckLevel::Ok, "calibrator.detected.normal", &[px(height)]))
        }
        ViewClass::Unknown => (CalibrationMethod::Normal, check(CheckLevel::Warn, "calibrator.detected.nothing", &[])),
    }
}

pub fn preflight(
    method: CalibrationMethod,
    manual: bool,
    preferences: &Preferences,
    detection: &Detection,
) -> Vec<Check> {
    use CheckLevel::{Fail, Ok, Warn};
    let p = preferences;
    let reading = detection.reading;
    let mut checks = Vec::new();

    let detected = match (reading.view.height, reading.view.fov) {
        (None, None) => check(Warn, "calibrator.check.nothing_detected", &[]),
        (height, fov) => check(
            Ok,
            "calibrator.check.detected",
            &[
                height.map_or("-".into(), px),
                fov.map_or("-".into(), px),
                reading.mouse_sensitivity.map_or("-".into(), decimal),
            ],
        ),
    };
    checks.push(detected);

    checks.push(match reading.open_command {
        CommandBinding::Key(key) => check(Ok, "calibrator.check.command_key", &[key.label().to_owned()]),
        CommandBinding::Unknown => check(Warn, "calibrator.check.command_key_unknown", &[]),
        CommandBinding::Unusable => check(Fail, "calibrator.check.command_key_unusable", &[]),
    });

    let tall = p.angle_adjustment_type == AngleAdjustmentType::Tall;
    match method {
        CalibrationMethod::Zoomed if !tall => checks.push(check(Fail, "calibrator.check.adjustment_not_tall", &[])),
        CalibrationMethod::Zoomed => checks.push(check(Ok, "calibrator.check.adjustment_tall", &[])),
        CalibrationMethod::Normal if tall => {
            checks.push(check(Warn, "calibrator.check.adjustment_tall_in_normal", &[]))
        }
        CalibrationMethod::Normal => checks.push(check(Ok, "calibrator.check.adjustment_ok", &[])),
        CalibrationMethod::Boat => {}
    }

    let class = detection.view_class(p);
    let height = reading.view.height.unwrap_or(0.0);
    match (method, class) {
        (CalibrationMethod::Zoomed, ViewClass::Normal) | (CalibrationMethod::Boat, ViewClass::Normal)
            if method == CalibrationMethod::Zoomed || tall =>
        {
            let setting = f64::from(p.resolution_height);
            checks.push(if setting < FALLBACK_TALL_HEIGHT {
                check(Fail, "calibrator.check.height_setting_not_tall", &[px(setting), px(height)])
            } else {
                check(Ok, "calibrator.check.window_not_tall", &[px(setting), px(height)])
            });
        }
        (CalibrationMethod::Zoomed, ViewClass::Unknown) => {
            checks.push(check(Warn, "calibrator.check.height_unknown", &[]))
        }
        (CalibrationMethod::Zoomed, ViewClass::Tall) => {
            let setting = f64::from(p.resolution_height);
            if !p.auto_detect_game_view && (height - setting).abs() > 0.5 {
                checks.push(check(Fail, "calibrator.check.height_mismatch", &[px(height), px(setting)]));
            } else {
                checks.push(check(Ok, "calibrator.check.height_ok", &[px(height)]));
            }
        }
        (CalibrationMethod::Normal, ViewClass::Tall) => {
            checks.push(check(Fail, "calibrator.check.window_tall_in_normal", &[px(height)]));
        }
        _ => {}
    }

    if method == CalibrationMethod::Zoomed {
        let setting = f64::from(p.game_fov);
        match reading.view.fov {
            None => checks.push(check(Warn, "calibrator.check.fov_unknown", &[px(setting)])),
            Some(fov) if !p.auto_detect_game_view && (fov - setting).abs() > 0.01 => {
                checks.push(check(Fail, "calibrator.check.fov_mismatch", &[px(fov), px(setting)]));
            }
            Some(fov) if (fov - 30.0).abs() > 0.01 && (fov - setting).abs() > 0.01 => {
                checks.push(check(Warn, "calibrator.check.fov_not_30", &[px(fov)]));
            }
            Some(fov) => checks.push(check(Ok, "calibrator.check.fov_ok", &[px(fov)])),
        }
    }

    if method == CalibrationMethod::Boat {
        if !p.use_precise_angle {
            checks.push(check(Warn, "calibrator.check.boat_mode_off", &[]));
        }
        let setting = if manual { f64::from(p.sensitivity_manual) } else { p.sensitivity_automatic };
        match reading.mouse_sensitivity {
            None => checks.push(check(Warn, "calibrator.check.sensitivity_unknown", &[decimal(setting)])),
            Some(game) if (game - setting).abs() > 1e-6 => {
                checks.push(check(Fail, "calibrator.check.sensitivity_mismatch", &[decimal(game), decimal(setting)]));
            }
            Some(game) => checks.push(check(Ok, "calibrator.check.sensitivity_ok", &[decimal(game)])),
        }
    }

    let correction = p.crosshair_correction;
    if correction.abs() > 0.1 {
        checks.push(check(Warn, "calibrator.check.crosshair_large", &[format_number(correction, 4)]));
    } else {
        checks.push(check(Ok, "calibrator.check.crosshair_ok", &[format_number(correction, 4)]));
    }
    checks
}

pub fn blocking(checks: &[Check]) -> bool {
    checks.iter().any(|c| c.level == CheckLevel::Fail)
}

#[cfg(test)]
mod tests {
    use oxeye_core::endereye::DetectedGameView;

    use super::*;

    fn detection(height: Option<f64>, fov: Option<f64>, sensitivity: Option<f64>) -> Detection {
        Detection {
            reading: GameViewReading {
                view: DetectedGameView { height, fov },
                exact: true,
                mouse_sensitivity: sensitivity,
                open_command: CommandBinding::Key(oxeye_input::GameKey::K),
            },
            display_height: Some(1440.0),
            boat_angle_registered: false,
        }
    }

    fn keys(checks: &[Check], level: CheckLevel) -> Vec<&'static str> {
        checks.iter().filter(|c| c.level == level).map(|c| c.key).collect()
    }

    fn eyezoom() -> Preferences {
        Preferences { angle_adjustment_type: AngleAdjustmentType::Tall, ..Default::default() }
    }

    #[test]
    fn the_method_is_suggested_from_the_window_and_boat_mode() {
        let p = Preferences::default();
        let tall = detection(Some(16384.0), Some(30.0), None);
        assert_eq!(suggest_method(&p, &tall).0, CalibrationMethod::Zoomed);
        assert_eq!(suggest_method(&p, &tall).1.args, ["16384"]);
        assert_eq!(suggest_method(&p, &detection(Some(1440.0), None, None)).0, CalibrationMethod::Normal);
        let (method, reason) = suggest_method(&p, &detection(None, None, None));
        assert_eq!((method, reason.level), (CalibrationMethod::Normal, CheckLevel::Warn));
        let boat = Preferences { use_precise_angle: true, ..Default::default() };
        assert_eq!(suggest_method(&boat, &tall).0, CalibrationMethod::Boat);
    }

    #[test]
    fn toolscreen_eyezoom_can_be_calibrated_in_a_window_that_stays_normal() {
        let detection = detection(Some(1440.0), Some(30.0), None);
        assert_eq!(suggest_method(&eyezoom(), &detection).0, CalibrationMethod::Zoomed);
        let checks = preflight(CalibrationMethod::Zoomed, false, &eyezoom(), &detection);
        assert!(checks.iter().all(|c| c.level == CheckLevel::Ok), "{checks:?}");

        let window_height = Preferences { resolution_height: 1440.0, ..eyezoom() };
        let checks = preflight(CalibrationMethod::Zoomed, false, &window_height, &detection);
        assert_eq!(keys(&checks, CheckLevel::Fail), ["calibrator.check.height_setting_not_tall"]);
    }

    #[test]
    fn an_unusable_open_command_key_is_blocked() {
        let mut detection = detection(Some(1080.0), None, None);
        let failed = |d: &Detection| {
            let checks = preflight(CalibrationMethod::Normal, false, &Preferences::default(), d);
            keys(&checks, CheckLevel::Fail).contains(&"calibrator.check.command_key_unusable")
        };
        assert!(!failed(&detection));
        detection.reading.open_command = CommandBinding::Unusable;
        assert!(failed(&detection));
    }

    #[test]
    fn a_correct_eyezoom_setup_passes() {
        let checks =
            preflight(CalibrationMethod::Zoomed, false, &eyezoom(), &detection(Some(16384.0), Some(30.0), None));
        assert!(!blocking(&checks), "{checks:?}");
        assert!(keys(&checks, CheckLevel::Warn).is_empty(), "{checks:?}");
    }

    #[test]
    fn zoomed_measuring_needs_the_tall_adjustment_a_tall_window_and_fov_30() {
        let checks = preflight(
            CalibrationMethod::Zoomed,
            false,
            &Preferences::default(),
            &detection(Some(1440.0), Some(70.0), None),
        );
        let fails = keys(&checks, CheckLevel::Fail);
        assert!(fails.contains(&"calibrator.check.adjustment_not_tall"));
        assert!(keys(&checks, CheckLevel::Ok).contains(&"calibrator.check.window_not_tall"));
        assert!(keys(&checks, CheckLevel::Warn).contains(&"calibrator.check.fov_not_30"));

        let matching_fov = Preferences { game_fov: 70.0, ..eyezoom() };
        let checks =
            preflight(CalibrationMethod::Zoomed, false, &matching_fov, &detection(Some(16384.0), Some(70.0), None));
        assert!(!keys(&checks, CheckLevel::Warn).contains(&"calibrator.check.fov_not_30"), "a matching manual FOV");

        let manual_view = Preferences { auto_detect_game_view: false, resolution_height: 8192.0, ..eyezoom() };
        let checks =
            preflight(CalibrationMethod::Zoomed, false, &manual_view, &detection(Some(16384.0), Some(50.0), None));
        let fails = keys(&checks, CheckLevel::Fail);
        assert!(fails.contains(&"calibrator.check.height_mismatch"));
        assert!(fails.contains(&"calibrator.check.fov_mismatch"));
    }

    #[test]
    fn normal_measuring_in_a_tall_window_is_blocked() {
        let checks =
            preflight(CalibrationMethod::Normal, false, &eyezoom(), &detection(Some(16384.0), Some(30.0), None));
        assert!(keys(&checks, CheckLevel::Fail).contains(&"calibrator.check.window_tall_in_normal"));
        assert!(keys(&checks, CheckLevel::Warn).contains(&"calibrator.check.adjustment_tall_in_normal"));
    }

    #[test]
    fn boat_measuring_needs_the_game_sensitivity() {
        let p = Preferences { use_precise_angle: true, ..Default::default() };
        let game = p.sensitivity_automatic;
        let checks = preflight(CalibrationMethod::Boat, false, &p, &detection(Some(1080.0), None, Some(game)));
        assert!(!blocking(&checks), "{checks:?}");
        let checks = preflight(CalibrationMethod::Boat, false, &p, &detection(Some(1080.0), None, Some(0.5)));
        assert!(keys(&checks, CheckLevel::Fail).contains(&"calibrator.check.sensitivity_mismatch"));
        let off = Preferences::default();
        let checks = preflight(CalibrationMethod::Boat, true, &off, &detection(None, None, None));
        let warnings = keys(&checks, CheckLevel::Warn);
        assert!(warnings.contains(&"calibrator.check.boat_mode_off"));
        assert!(warnings.contains(&"calibrator.check.sensitivity_unknown"));
        assert!(warnings.contains(&"calibrator.check.nothing_detected"));
    }

    #[test]
    fn boat_measuring_with_a_zoom_needs_the_zoom_height() {
        let detection = detection(Some(1300.0), Some(30.0), Some(0.5));
        let failed = |height| {
            let p = Preferences { use_precise_angle: true, resolution_height: height, ..eyezoom() };
            keys(&preflight(CalibrationMethod::Boat, false, &p, &detection), CheckLevel::Fail)
                .contains(&"calibrator.check.height_setting_not_tall")
        };
        assert!(failed(1300.0));
        assert!(!failed(16384.0));
    }

    #[test]
    fn a_large_crosshair_correction_is_questioned() {
        let p = Preferences { crosshair_correction: 0.3, ..Default::default() };
        let checks = preflight(CalibrationMethod::Normal, false, &p, &detection(Some(1080.0), None, None));
        assert!(keys(&checks, CheckLevel::Warn).contains(&"calibrator.check.crosshair_large"));
    }
}
