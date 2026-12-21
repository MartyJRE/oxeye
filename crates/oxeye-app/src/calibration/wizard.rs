//! The calibration wizard: method → checklist → measure → review → save.

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::{self, Color32, RichText, Ui};
use oxeye_core::calibration::{
    analyze, corrected_crosshair, example_certainty, Analysis, CalibrationMethod, Center, SigmaTarget, ThrowStatus,
    ViewClass,
};
use oxeye_core::model::datastate::calibrator::{ThrowRejection, ThrowValidation};
use oxeye_core::position::OverworldRay;
use oxeye_core::preferences::{AngleAdjustmentType, Preferences};
use oxeye_services::i18n::{Arg, I18n};
use oxeye_services::theme::Theme;

use super::history::CalibrationRecord;
use super::preflight::{blocking, preflight, suggest_method, Check, CheckLevel, Detection};
use super::{paint_histogram, CalibrationSession, CalibrationSnapshot, KeyTyper, SessionConfig};
use crate::core::CalibrationInput;
use crate::ui::color;
use crate::widgets::format_number;

const RED: Color32 = Color32::from_rgb(0xCC, 0x6E, 0x72);
const ORANGE: Color32 = Color32::from_rgb(0xD9, 0xA4, 0x41);
/// Nobody walks this far between a teleport and the measurement by accident.
const MISSED_TELEPORT_BLOCKS: f64 = 10.0;
const GREEN: Color32 = Color32::from_rgb(0x7F, 0xB0, 0x69);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizardStep {
    Method,
    Checklist,
    Measure,
    Review,
}

/// What the wizard needs from the app each frame.
pub struct WizardEnv<'a> {
    pub i18n: &'a I18n,
    pub theme: &'a Theme,
    pub preferences: &'a Preferences,
    pub detection: Detection,
}

impl WizardEnv<'_> {
    fn t(&self, key: &str) -> String {
        self.i18n.get(key, &[]).unwrap_or_else(|_| key.to_owned())
    }

    fn t_with(&self, key: &str, args: &[String]) -> String {
        let args: Vec<Arg> = args.iter().map(|a| Arg::Str(a.clone())).collect();
        self.i18n.get(key, &args).unwrap_or_else(|_| key.to_owned())
    }

    fn check_text(&self, check: &Check) -> String {
        self.t_with(check.key, &check.args)
    }
}

/// A finished calibration for the app to apply.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveRequest {
    pub target: SigmaTarget,
    pub sigma: f64,
    pub crosshair_correction: Option<f64>,
    pub record: CalibrationRecord,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WizardOutcome {
    Open,
    /// The checklist is done: start a measuring session with [`CalibrationWizard::start_session`].
    StartMeasuring,
    Cancel,
    Save(SaveRequest),
}

type PreviewKey = (u64, u64, CalibrationMethod, bool);

pub struct CalibrationWizard {
    manual: bool,
    step: WizardStep,
    method: CalibrationMethod,
    method_chosen: bool,
    save_as_alternative: bool,
    override_checklist: bool,
    session: Option<CalibrationSession>,
    pending_config: Option<SessionConfig>,
    /// The player's include (`true`) or exclude (`false`) choice per throw id.
    overrides: HashMap<u64, bool>,
    correct_bias: bool,
    confirm_out_of_range: bool,
    preview: Option<(PreviewKey, (f64, f64))>,
}

impl CalibrationWizard {
    pub fn new(manual: bool) -> Self {
        Self {
            manual,
            step: WizardStep::Method,
            method: CalibrationMethod::Normal,
            method_chosen: false,
            save_as_alternative: false,
            override_checklist: false,
            session: None,
            pending_config: None,
            overrides: HashMap::new(),
            correct_bias: false,
            confirm_out_of_range: false,
            preview: None,
        }
    }

    pub fn step(&self) -> WizardStep {
        self.step
    }

    pub fn method(&self) -> CalibrationMethod {
        self.method
    }

    pub fn is_manual(&self) -> bool {
        self.manual
    }

    pub fn session(&self) -> Option<&CalibrationSession> {
        self.session.as_ref()
    }

    pub fn title_key(&self) -> &'static str {
        match (self.method, self.manual) {
            (CalibrationMethod::Boat, _) if self.step != WizardStep::Method => "calibrator.title_boat",
            (_, true) => "calibrator.title_manual",
            _ => "calibrator.title",
        }
    }

    fn target(&self, preferences: &Preferences) -> SigmaTarget {
        let zoomed_sigma_in_use = preferences.effective().sigma_by_view;
        SigmaTarget::of(self.method, self.manual, self.save_as_alternative, zoomed_sigma_in_use)
    }

    fn available_methods(&self) -> Vec<CalibrationMethod> {
        if self.manual {
            vec![CalibrationMethod::Normal, CalibrationMethod::Boat]
        } else {
            CalibrationMethod::ALL.to_vec()
        }
    }

    /// Starts measuring after [`WizardOutcome::StartMeasuring`]; the returned sender goes to the core.
    pub fn start_session(
        &mut self,
        preferences: &Preferences,
        typer: Result<Box<dyn KeyTyper>, String>,
        wake: Box<dyn Fn() + Send>,
    ) -> Sender<CalibrationInput> {
        let config = self.pending_config.take().unwrap_or(SessionConfig {
            method: self.method,
            manual: self.manual,
            validation: None,
        });
        let (session, sender) = CalibrationSession::start(config, preferences, typer, wake);
        self.session = Some(session);
        self.overrides.clear();
        self.correct_bias = false;
        self.confirm_out_of_range = false;
        self.step = WizardStep::Measure;
        sender
    }

    fn analysis(&self, snapshot: &CalibrationSnapshot) -> Analysis {
        let overrides: Vec<Option<bool>> = snapshot.ids.iter().map(|id| self.overrides.get(id).copied()).collect();
        analyze(&snapshot.errors, &overrides, self.correct_bias)
    }

    pub fn show(&mut self, ui: &mut Ui, env: &WizardEnv) -> WizardOutcome {
        self.steps_header(ui, env);
        ui.separator();
        match self.step {
            WizardStep::Method => self.method_step(ui, env),
            WizardStep::Checklist => self.checklist_step(ui, env),
            WizardStep::Measure => self.measure_step(ui, env),
            WizardStep::Review => self.review_step(ui, env),
        }
    }

    fn steps_header(&self, ui: &mut Ui, env: &WizardEnv) {
        let steps = [
            (WizardStep::Method, "calibrator.step.method"),
            (WizardStep::Checklist, "calibrator.step.checklist"),
            (WizardStep::Measure, "calibrator.step.measure"),
            (WizardStep::Review, "calibrator.step.review"),
        ];
        ui.horizontal(|ui| {
            for (i, (step, key)) in steps.into_iter().enumerate() {
                if i > 0 {
                    ui.label(RichText::new(">").color(color(env.theme.text_weak)));
                }
                let text = format!("{} {}", i + 1, env.t(key));
                let text = if step == self.step {
                    RichText::new(text).strong().color(color(env.theme.text_title))
                } else {
                    RichText::new(text).color(color(env.theme.text_weak))
                };
                ui.label(text);
            }
        });
    }

    // ---- 1: method ----

    fn method_step(&mut self, ui: &mut Ui, env: &WizardEnv) -> WizardOutcome {
        let (suggested, reason) = suggest_method(env.preferences, &env.detection);
        if !self.method_chosen {
            self.method =
                if self.available_methods().contains(&suggested) { suggested } else { CalibrationMethod::Normal };
        }
        ui.add(egui::Label::new(env.t("calibrator.explanation")).wrap());
        ui.add_space(6.0);
        let reason_color = if reason.level == CheckLevel::Ok { color(env.theme.text_neutral) } else { ORANGE };
        ui.label(RichText::new(env.check_text(&reason)).color(reason_color));
        ui.add_space(6.0);
        for method in self.available_methods() {
            let key = format!("calibrator.method.{}", method.id());
            if ui.radio(self.method == method, env.t(&key)).clicked() {
                self.method = method;
                self.method_chosen = true;
            }
            ui.indent(key.clone(), |ui| {
                ui.label(
                    RichText::new(env.t(&format!("{key}_explanation"))).size(11.5).color(color(env.theme.text_weak)),
                );
            });
        }
        ui.add_space(6.0);
        let can_be_alternative = !self.manual && self.method != CalibrationMethod::Boat && env.preferences.use_alt_std;
        if !can_be_alternative {
            self.save_as_alternative = false;
        }
        if can_be_alternative {
            ui.checkbox(&mut self.save_as_alternative, env.t("calibrator.save_as_alternative"));
        }
        ui.label(env.t_with("calibrator.target", &[target_label(env, self.target(env.preferences))]));
        ui.add_space(10.0);
        let mut outcome = WizardOutcome::Open;
        ui.horizontal(|ui| {
            if ui.button(env.t("calibrator.cancel")).clicked() {
                outcome = WizardOutcome::Cancel;
            }
            if ui.button(env.t("calibrator.next")).clicked() {
                self.step = WizardStep::Checklist;
                self.override_checklist = false;
            }
        });
        outcome
    }

    // ---- 2: checklist ----

    fn checklist_step(&mut self, ui: &mut Ui, env: &WizardEnv) -> WizardOutcome {
        let checks = preflight(self.method, self.manual, env.preferences, &env.detection);
        ui.label(env.t("calibrator.checklist_explanation"));
        ui.add_space(6.0);
        for check in &checks {
            let (mark, mark_color) = match check.level {
                CheckLevel::Ok => ("OK", GREEN),
                CheckLevel::Warn => ("!", ORANGE),
                CheckLevel::Fail => ("X", RED),
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(mark).monospace().strong().color(mark_color));
                ui.add(egui::Label::new(env.check_text(check)).wrap());
            });
        }
        ui.add_space(6.0);
        ui.add(egui::Label::new(env.t(start_key(self.manual))).wrap());
        let blocked = blocking(&checks);
        if blocked {
            ui.add_space(6.0);
            ui.checkbox(&mut self.override_checklist, RichText::new(env.t("calibrator.override_checklist")).color(RED));
        }
        ui.add_space(10.0);
        let mut outcome = WizardOutcome::Open;
        ui.horizontal(|ui| {
            if ui.button(env.t("calibrator.back")).clicked() {
                self.step = WizardStep::Method;
            }
            let ready = !blocked || self.override_checklist;
            if ui.add_enabled(ready, egui::Button::new(env.t("calibrator.start_measuring"))).clicked() {
                self.pending_config = Some(SessionConfig {
                    method: self.method,
                    manual: self.manual,
                    validation: Some(ThrowValidation {
                        max_abs_error: self.method.implausible_error_degrees(),
                        expected_view: if self.manual { None } else { self.method.expected_view() },
                        display_height: env.detection.display_height,
                        configured_tall_height: f64::from(env.preferences.resolution_height),
                    }),
                });
                outcome = WizardOutcome::StartMeasuring;
            }
        });
        outcome
    }

    // ---- 3: measure ----

    fn measure_step(&mut self, ui: &mut Ui, env: &WizardEnv) -> WizardOutcome {
        let Some(snapshot) = self.session.as_ref().map(CalibrationSession::snapshot) else {
            self.step = WizardStep::Checklist;
            return WizardOutcome::Open;
        };
        let analysis = self.analysis(&snapshot);
        let zoomed = self.method == CalibrationMethod::Zoomed
            || (self.method == CalibrationMethod::Boat
                && !self.manual
                && env.preferences.angle_adjustment_type == AngleAdjustmentType::Tall);
        let throw_key = match (self.manual, zoomed) {
            (true, _) => "calibrator.throw_label_manual",
            (_, true) => "calibrator.throw_label_zoomed",
            _ => "calibrator.throw_label",
        };
        let stage = snapshot.stage();
        for (i, key) in [start_key(self.manual), throw_key, "calibrator.measure_hint"].into_iter().enumerate() {
            let (c, size) = if i == stage || (zoomed && (i, stage) == (1, 2)) {
                (env.theme.text_slightly_strong, 14.0)
            } else {
                (env.theme.text_weak, 11.5)
            };
            ui.add(egui::Label::new(RichText::new(env.t(key)).size(size).color(color(c))).wrap());
        }
        if let Some(error) = &snapshot.typing_error {
            ui.colored_label(RED, error);
        }
        if let Some(rejection) = snapshot.last_rejection {
            ui.colored_label(ORANGE, rejection_text(env, rejection));
        }
        ui.separator();
        let mut remove = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(330.0);
                remove = self.throw_table(ui, env, &snapshot, &analysis);
            });
            ui.vertical(|ui| {
                let accepted: Vec<f64> = snapshot
                    .errors
                    .iter()
                    .zip(&analysis.statuses)
                    .filter(|(_, s)| s.counts())
                    .map(|(e, _)| *e)
                    .collect();
                paint_histogram(ui, env.theme, &accepted, egui::vec2(ui.available_width().max(200.0), 150.0));
                progress(ui, env, &analysis, self.method);
            });
        });
        if let (Some(index), Some(session)) = (remove, &self.session) {
            session.remove_throw(index, env.preferences);
        }
        ui.add_space(8.0);
        let mut outcome = WizardOutcome::Open;
        ui.horizontal(|ui| {
            if ui.button(env.t("calibrator.cancel")).clicked() {
                outcome = WizardOutcome::Cancel;
            }
            if ui.add_enabled(snapshot.throws.is_empty(), egui::Button::new(env.t("calibrator.back"))).clicked() {
                self.session = None;
                self.step = WizardStep::Checklist;
            }
            let undo = egui::Button::new(env.t("calibrator.undo_last"));
            if ui.add_enabled(!snapshot.throws.is_empty(), undo).clicked() {
                if let Some(session) = &self.session {
                    session.remove_throw(snapshot.throws.len() - 1, env.preferences);
                }
            }
            let can_review = snapshot.stronghold_determined && analysis.estimate.is_some();
            if ui.add_enabled(can_review, egui::Button::new(env.t("calibrator.review"))).clicked() {
                self.step = WizardStep::Review;
            }
        });
        outcome
    }

    /// Lists the throws; returns the index of a throw to measure again.
    fn throw_table(
        &mut self,
        ui: &mut Ui,
        env: &WizardEnv,
        snapshot: &CalibrationSnapshot,
        analysis: &Analysis,
    ) -> Option<usize> {
        let mut remove = None;
        egui::ScrollArea::vertical().id_salt("calibration-throws").max_height(220.0).stick_to_bottom(true).show(
            ui,
            |ui| {
                egui::Grid::new("calibration-throw-grid").striped(true).num_columns(5).show(ui, |ui| {
                    ui.label(RichText::new("#").strong());
                    ui.label(RichText::new(env.t("angle")).strong());
                    ui.label(RichText::new(env.t("error")).strong());
                    ui.label(RichText::new(env.t("calibrator.status")).strong());
                    ui.label("");
                    ui.end_row();
                    for (i, throw) in snapshot.throws.iter().enumerate() {
                        let status = analysis.statuses.get(i).copied();
                        let highlight = match status {
                            Some(ThrowStatus::Outlier | ThrowStatus::IncludedOutlier) => Some(ORANGE),
                            Some(ThrowStatus::Excluded) => Some(color(env.theme.text_weak)),
                            _ => None,
                        };
                        let text = |s: String| match highlight {
                            Some(c) => RichText::new(s).color(c),
                            None => RichText::new(s),
                        };
                        ui.label(text(format!("{}", i + 1)));
                        let mut angle = format!("{:.3}", throw.horizontal_angle());
                        if throw.correction_increments != 0 {
                            angle += &format!(" ({:+})", throw.correction_increments);
                        }
                        ui.label(text(angle));
                        let error = snapshot.errors.get(i).map_or_else(|| "-".to_owned(), |e| format!("{e:+.4}"));
                        ui.label(text(error));
                        let status_key = match status {
                            Some(ThrowStatus::Accepted) | None => "calibrator.status.accepted",
                            Some(ThrowStatus::Outlier) => "calibrator.status.outlier",
                            Some(ThrowStatus::Excluded) => "calibrator.status.excluded",
                            Some(ThrowStatus::IncludedOutlier) => "calibrator.status.included_outlier",
                        };
                        ui.label(text(env.t(status_key)));
                        ui.horizontal(|ui| {
                            if let (Some(status), Some(id)) = (status, snapshot.ids.get(i)) {
                                let (key, include) = if status.counts() {
                                    ("calibrator.exclude", false)
                                } else {
                                    ("calibrator.include", true)
                                };
                                if ui.small_button(env.t(key)).clicked() {
                                    self.overrides.insert(*id, include);
                                }
                            }
                            if ui.small_button(env.t("calibrator.redo")).clicked() {
                                remove = Some(i);
                            }
                        });
                        ui.end_row();
                    }
                });
            },
        );
        remove
    }

    // ---- 4: review ----

    fn review_step(&mut self, ui: &mut Ui, env: &WizardEnv) -> WizardOutcome {
        let Some(snapshot) = self.session.as_ref().map(CalibrationSession::snapshot) else {
            self.step = WizardStep::Checklist;
            return WizardOutcome::Open;
        };
        let analysis = self.analysis(&snapshot);
        let decimals = self.method.decimals();
        let fmt = |v: f64| format!("{v:.decimals$}");
        let Some(estimate) = analysis.estimate else {
            self.step = WizardStep::Measure;
            return WizardOutcome::Open;
        };
        ui.label(RichText::new(env.t_with("calibrator.result", &[fmt(estimate.sigma)])).size(16.0).strong());
        ui.label(env.t_with(
            "calibrator.result_interval",
            &[fmt(estimate.lower), fmt(estimate.upper), analysis.accepted.to_string()],
        ));
        let center_key =
            if analysis.center == Center::Mean { "calibrator.center_mean" } else { "calibrator.center_zero" };
        ui.label(RichText::new(env.t(center_key)).size(11.5).color(color(env.theme.text_weak)));
        if let Some(robust) = analysis.robust {
            ui.label(env.t_with("calibrator.robust", &[fmt(robust)]));
            if analysis.estimators_disagree {
                ui.add(egui::Label::new(RichText::new(env.t("calibrator.estimators_disagree")).color(ORANGE)).wrap());
            }
        }
        ui.separator();

        if let Some(bias) = analysis.bias {
            if analysis.bias_significant || self.correct_bias {
                let current = env.preferences.crosshair_correction;
                let corrected = corrected_crosshair(current, bias.mean);
                ui.add(
                    egui::Label::new(
                        RichText::new(env.t_with(
                            "calibrator.bias_detected",
                            &[format!("{:+.4}", bias.mean), format_number(bias.p_value, 4)],
                        ))
                        .color(ORANGE),
                    )
                    .wrap(),
                );
                ui.checkbox(
                    &mut self.correct_bias,
                    env.t_with("calibrator.bias_correct", &[format!("{current:.4}"), format!("{corrected:.4}")]),
                );
            } else {
                ui.label(env.t_with("calibrator.no_bias", &[format!("{:+.4}", bias.mean)]));
            }
        }

        let (low, high) = self.method.sane_range(self.manual);
        let in_range = (low..=high).contains(&estimate.sigma);
        if !in_range {
            ui.add(
                egui::Label::new(
                    RichText::new(env.t_with("calibrator.out_of_range", &[fmt(low), fmt(high)])).color(RED),
                )
                .wrap(),
            );
            ui.checkbox(&mut self.confirm_out_of_range, env.t("calibrator.confirm_out_of_range"));
        }
        ui.separator();

        let target = self.target(env.preferences);
        let old = target.get(env.preferences);
        let (old_certainty, new_certainty) = self.preview(env.preferences, old, estimate.sigma);
        ui.label(env.t_with("calibrator.before_after", &[target_label(env, target), fmt(old), fmt(estimate.sigma)]));
        ui.label(env.t_with(
            "calibrator.example",
            &[
                format_number(self.method.example_baseline(self.manual), 0),
                percent(old_certainty),
                percent(new_certainty),
            ],
        ));
        ui.separator();

        let mut blockers = Vec::new();
        if !analysis.precise_enough() {
            blockers.push(env.t_with("calibrator.needs_more", &[analysis.throws_needed().to_string()]));
        }
        if !in_range && !self.confirm_out_of_range {
            blockers.push(env.t("calibrator.needs_range_confirmation"));
        }
        for blocker in &blockers {
            ui.colored_label(ORANGE, blocker);
        }
        let mut outcome = WizardOutcome::Open;
        ui.horizontal(|ui| {
            if ui.button(env.t("calibrator.back_to_measuring")).clicked() {
                self.step = WizardStep::Measure;
            }
            if ui.add_enabled(blockers.is_empty(), egui::Button::new(env.t("calibrator.save"))).clicked() {
                let crosshair_correction = (self.correct_bias && analysis.center == Center::Mean)
                    .then(|| analysis.bias.map(|b| corrected_crosshair(env.preferences.crosshair_correction, b.mean)))
                    .flatten();
                let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
                outcome = WizardOutcome::Save(SaveRequest {
                    target,
                    sigma: estimate.sigma,
                    crosshair_correction,
                    record: CalibrationRecord {
                        timestamp,
                        method: self.method.id().to_owned(),
                        manual: self.manual,
                        target: target.key().to_owned(),
                        sigma: estimate.sigma,
                        throws: analysis.accepted,
                        ci_lower: estimate.lower,
                        ci_upper: estimate.upper,
                        crosshair_correction,
                        previous_sigma: None,
                        previous_crosshair_correction: None,
                    },
                });
            }
        });
        outcome
    }

    fn preview(&mut self, preferences: &Preferences, old: f64, new: f64) -> (f64, f64) {
        let key = (old.to_bits(), new.to_bits(), self.method, self.manual);
        if let Some((cached, values)) = self.preview {
            if cached == key {
                return values;
            }
        }
        let values = (
            example_certainty(self.method, self.manual, old, preferences),
            example_certainty(self.method, self.manual, new, preferences),
        );
        self.preview = Some((key, values));
        values
    }
}

fn start_key(manual: bool) -> &'static str {
    if manual {
        "calibrator.command_label_manual"
    } else {
        "calibrator.start_label"
    }
}

fn target_label(env: &WizardEnv, target: SigmaTarget) -> String {
    let key = match target {
        SigmaTarget::Sigma => "settings.standard_deviation",
        SigmaTarget::SigmaAlt => "settings.alt_standard_deviation",
        SigmaTarget::SigmaManual => "settings.standard_deviation_manual",
        SigmaTarget::SigmaBoat => "settings.boat_standard_deviation",
        SigmaTarget::SigmaZoomed => "settings.standard_deviation_zoomed",
    };
    env.t(key).trim().trim_end_matches(':').to_owned()
}

fn percent(value: f64) -> String {
    format_number(value * 100.0, 1)
}

pub fn rejection_text(env: &WizardEnv, rejection: ThrowRejection) -> String {
    match rejection {
        ThrowRejection::Moved { distance } if distance > MISSED_TELEPORT_BLOCKS => {
            let key = env.detection.reading.open_command.key().label().to_owned();
            env.t_with("calibrator.rejected.not_teleported", &[format_number(distance, 0), key])
        }
        ThrowRejection::Moved { distance } => env.t_with("calibrator.rejected.moved", &[format_number(distance, 2)]),
        ThrowRejection::BelowHorizon { pitch } => {
            env.t_with("calibrator.rejected.below_horizon", &[format_number(pitch, 1)])
        }
        ThrowRejection::ImplausibleAngle { error } => {
            env.t_with("calibrator.rejected.implausible", &[format!("{error:+.2}")])
        }
        ThrowRejection::WrongView { height, expected } => {
            let key = if expected == ViewClass::Tall {
                "calibrator.rejected.expected_tall"
            } else {
                "calibrator.rejected.expected_normal"
            };
            env.t_with(key, &[format_number(height, 0)])
        }
    }
}

fn progress(ui: &mut Ui, env: &WizardEnv, analysis: &Analysis, method: CalibrationMethod) {
    let decimals = method.decimals();
    let text = format!("{}/{}", analysis.accepted, analysis.required_throws);
    ui.add(egui::ProgressBar::new(analysis.progress()).text(text));
    let needed = analysis.throws_needed();
    if needed > 0 {
        ui.label(env.t_with("calibrator.more_needed", &[needed.to_string()]));
    } else {
        ui.colored_label(GREEN, env.t("calibrator.enough"));
    }
    if let Some(estimate) = analysis.estimate {
        ui.label(env.t_with("calibrator.live_std", &[format!("{:.decimals$}", estimate.sigma)]));
    }
    let outliers = analysis.statuses.iter().filter(|s| **s == ThrowStatus::Outlier).count();
    if outliers > 0 {
        ui.colored_label(ORANGE, env.t_with("calibrator.outliers_left_out", &[outliers.to_string()]));
    }
}
