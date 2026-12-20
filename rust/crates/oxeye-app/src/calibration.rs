//! The calibration dialog, a port of `CalibrationDialog` on top of the core's [`Calibrator`].
//!
//! While a session is open the core hands it all clipboard input and the angle hotkeys. A worker thread feeds the
//! calibrator and performs the keystrokes it asks for (teleport commands typed into Minecraft), because typing
//! takes seconds and must not block the window or the clipboard thread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, Stroke, Ui};
use oxeye_core::endereye::EnderEyeThrow;
use oxeye_core::model::datastate::calibrator::{Calibrator, CalibratorStep, KEY_PRESS_DELAY_MS};
use oxeye_core::position::OverworldRay;
use oxeye_core::preferences::{AngleAdjustmentDisplayType, Preferences};
use oxeye_core::settings::CalculatorSettings;
use oxeye_input::{ClipboardInput, KeyPresser};
use oxeye_services::i18n::I18n;
use oxeye_services::theme::Theme;

use crate::core::CalibrationInput;
use crate::ui::color;
use crate::widgets::format_number;

pub const HISTOGRAM_BINS: usize = 11;

/// Which preference the measured standard deviation ends up in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationKind {
    Normal,
    Manual,
    Boat,
}

impl CalibrationKind {
    /// Boat measurements take precedence, like `isBoatCalibrator`.
    pub fn of(preferences: &Preferences, manual: bool) -> Self {
        if preferences.use_precise_angle {
            Self::Boat
        } else if manual {
            Self::Manual
        } else {
            Self::Normal
        }
    }

    pub fn title_key(self) -> &'static str {
        match self {
            Self::Boat => "calibrator.title_boat",
            Self::Manual => "calibrator.title_manual",
            Self::Normal => "calibrator.title",
        }
    }

    fn decimals(self) -> usize {
        if self == Self::Boat {
            5
        } else {
            4
        }
    }

    pub fn apply(self, preferences: &mut Preferences, std: f64) {
        let std = std as f32;
        match self {
            Self::Boat => preferences.sigma_boat = std,
            Self::Manual => preferences.sigma_manual = std,
            Self::Normal => preferences.sigma = std,
        }
    }
}

/// Performs the keystrokes of a [`CalibratorStep`].
pub trait KeyTyper: Send {
    fn perform(&mut self, step: &CalibratorStep) -> Result<(), String>;
}

pub struct SystemTyper(KeyPresser);

impl SystemTyper {
    pub fn new() -> Result<Self, String> {
        KeyPresser::new().map(Self)
    }
}

impl KeyTyper for SystemTyper {
    fn perform(&mut self, step: &CalibratorStep) -> Result<(), String> {
        match step {
            CalibratorStep::PressEnter => self.0.enter(),
            CalibratorStep::ReleaseC => self.0.release_c(),
            CalibratorStep::Command(command) => {
                self.0.open_command()?;
                std::thread::sleep(Duration::from_millis(KEY_PRESS_DELAY_MS));
                self.0.paste(command)?;
                self.0.enter()
            }
            CalibratorStep::Sleep { millis } => {
                std::thread::sleep(Duration::from_millis(*millis));
                Ok(())
            }
        }
    }
}

/// What the dialog shows, copied out of the worker's calibrator.
#[derive(Debug, Clone, Default)]
pub struct CalibrationSnapshot {
    pub ready_to_calibrate: bool,
    pub stronghold_determined: bool,
    /// Valid when `stronghold_determined`.
    pub std: f64,
    pub errors: Vec<f64>,
    pub throws: Vec<EnderEyeThrow>,
    /// Why typing into Minecraft failed, if it did.
    pub typing_error: Option<String>,
}

impl CalibrationSnapshot {
    /// The highlighted instruction: 0 start, 1 first throw, 2 keep measuring.
    pub fn stage(&self) -> usize {
        match (self.ready_to_calibrate, self.throws.is_empty()) {
            (false, _) => 0,
            (true, true) => 1,
            (true, false) => 2,
        }
    }
}

pub struct CalibrationSession {
    snapshot: Arc<Mutex<CalibrationSnapshot>>,
    cancelled: Arc<AtomicBool>,
    kind: CalibrationKind,
    manual: bool,
}

fn random_source() -> impl FnMut() -> f64 {
    let mut state = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0x9E37_79B9, |d| d.as_nanos() as u64) | 1;
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    }
}

impl CalibrationSession {
    /// Starts the worker. Feed it through the returned sender, which the core holds while the dialog is open.
    pub fn start(
        preferences: &Preferences,
        manual: bool,
        typer: Result<Box<dyn KeyTyper>, String>,
        wake: Box<dyn Fn() + Send>,
    ) -> (Self, Sender<CalibrationInput>) {
        let kind = CalibrationKind::of(preferences, manual);
        let snapshot = Arc::new(Mutex::new(CalibrationSnapshot::default()));
        let cancelled = Arc::new(AtomicBool::new(false));
        let (sender, receiver) = mpsc::channel();
        let settings = CalculatorSettings::new(preferences.use_adv_statistics, preferences.mc_version);
        let (worker_snapshot, worker_cancelled) = (snapshot.clone(), cancelled.clone());
        // The calibrator holds a non-`Send` random source, so it is built on the thread that uses it.
        std::thread::Builder::new()
            .name("calibration".into())
            .spawn(move || {
                let calibrator = Calibrator::new(settings, kind == CalibrationKind::Boat, manual, random_source());
                let worker = Worker { calibrator, snapshot: worker_snapshot, cancelled: worker_cancelled, typer, wake };
                worker.run(receiver);
            })
            .expect("failed to spawn a thread");
        (Self { snapshot, cancelled, kind, manual }, sender)
    }

    pub fn kind(&self) -> CalibrationKind {
        self.kind
    }

    pub fn is_manual(&self) -> bool {
        self.manual
    }

    pub fn snapshot(&self) -> CalibrationSnapshot {
        self.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }
}

impl Drop for CalibrationSession {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
}

struct Worker {
    calibrator: Calibrator,
    snapshot: Arc<Mutex<CalibrationSnapshot>>,
    cancelled: Arc<AtomicBool>,
    typer: Result<Box<dyn KeyTyper>, String>,
    wake: Box<dyn Fn() + Send>,
}

impl Worker {
    fn run(mut self, inputs: Receiver<CalibrationInput>) {
        if let Some(error) = self.typer.as_ref().err().cloned() {
            self.update(|s| s.typing_error = Some(error), None);
        }
        for input in inputs {
            let (steps, preferences) = match input {
                CalibrationInput::Clipboard(ClipboardInput::Detailed(position), preferences) => {
                    (self.calibrator.on_new_detailed_player_position_inputted(&position, &preferences), preferences)
                }
                CalibrationInput::Clipboard(ClipboardInput::Limited(position), preferences) => {
                    (self.calibrator.on_new_limited_player_position_inputted(&position, &preferences), preferences)
                }
                CalibrationInput::Clipboard(ClipboardInput::F3I(_), _) => continue,
                CalibrationInput::Increment(preferences) => {
                    self.calibrator.on_increment_hotkey(&preferences);
                    (Vec::new(), preferences)
                }
                CalibrationInput::Decrement(preferences) => {
                    self.calibrator.on_decrement_hotkey(&preferences);
                    (Vec::new(), preferences)
                }
            };
            self.update(|_| {}, Some(&preferences));
            self.type_steps(&steps);
        }
    }

    fn type_steps(&mut self, steps: &[CalibratorStep]) {
        let Ok(typer) = &mut self.typer else { return };
        for step in steps {
            if self.cancelled.load(Ordering::SeqCst) {
                return;
            }
            if let Err(error) = typer.perform(step) {
                self.update(|s| s.typing_error = Some(error), None);
                return;
            }
        }
    }

    fn update(&mut self, change: impl FnOnce(&mut CalibrationSnapshot), preferences: Option<&Preferences>) {
        {
            let mut snapshot = self.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(preferences) = preferences {
                let version = preferences.mc_version;
                snapshot.ready_to_calibrate = self.calibrator.is_ready_to_calibrate();
                snapshot.stronghold_determined = self.calibrator.is_stronghold_determined();
                snapshot.std = self.calibrator.std(version);
                snapshot.errors = self.calibrator.errors(version).unwrap_or_default();
                snapshot.throws = self.calibrator.throws().to_vec();
            }
            change(&mut snapshot);
        }
        (self.wake)();
    }
}

// ---- statistics ----

/// The regularised lower incomplete gamma function P(a, x).
fn gamma_p(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let ln_gamma_a = ln_gamma(a);
    if x < a + 1.0 {
        let (mut term, mut sum, mut n) = (1.0 / a, 1.0 / a, a);
        for _ in 0..500 {
            n += 1.0;
            term *= x / n;
            sum += term;
            if term.abs() < sum.abs() * 1e-15 {
                break;
            }
        }
        sum * (-x + a * x.ln() - ln_gamma_a).exp()
    } else {
        let tiny = 1e-300;
        let (mut b, mut c, mut d) = (x + 1.0 - a, 1.0 / tiny, 1.0 / (x + 1.0 - a));
        let mut h = d;
        for i in 1..500 {
            let an = -f64::from(i) * (f64::from(i) - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < tiny {
                d = tiny;
            }
            c = b + an / c;
            if c.abs() < tiny {
                c = tiny;
            }
            d = 1.0 / d;
            let delta = d * c;
            h *= delta;
            if (delta - 1.0).abs() < 1e-15 {
                break;
            }
        }
        1.0 - (-x + a * x.ln() - ln_gamma_a).exp() * h
    }
}

fn ln_gamma(x: f64) -> f64 {
    const COEFFICIENTS: [f64; 6] = [
        76.180_091_729_471_46,
        -86.505_320_329_416_77,
        24.014_098_240_830_91,
        -1.231_739_572_450_155,
        0.120_865_097_386_617_9e-2,
        -0.539_523_938_495_3e-5,
    ];
    let mut y = x;
    let tmp = x + 5.5 - (x + 0.5) * (x + 5.5).ln();
    let mut series = 1.000_000_000_190_015;
    for c in COEFFICIENTS {
        y += 1.0;
        series += c / y;
    }
    -tmp + (2.506_628_274_631_000_5 * series / x).ln()
}

/// `ChiSquaredDistribution.of(degrees_of_freedom).inverseCumulativeProbability(p)`.
pub fn chi_squared_quantile(p: f64, degrees_of_freedom: f64) -> f64 {
    let (mut low, mut high) = (0.0, degrees_of_freedom.max(1.0));
    while gamma_p(degrees_of_freedom / 2.0, high / 2.0) < p {
        high *= 2.0;
    }
    for _ in 0..200 {
        let middle = (low + high) / 2.0;
        if gamma_p(degrees_of_freedom / 2.0, middle / 2.0) < p {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

/// The 75% confidence interval of the standard deviation, as Java computes it.
pub fn confidence_interval(sample_std: f64, number_of_throws: usize) -> Option<(f64, f64)> {
    let degrees = number_of_throws.checked_sub(1).filter(|d| *d > 0)? as f64;
    let significance = 0.25;
    let lower = sample_std * (degrees / chi_squared_quantile(1.0 - significance / 2.0, degrees)).sqrt();
    let upper = sample_std * (degrees / chi_squared_quantile(significance / 2.0, degrees)).sqrt();
    Some((lower, upper))
}

// ---- histogram ----

/// The bounds and bin counts of `Histogram`.
pub fn histogram(errors: &[f64]) -> (Vec<usize>, f32) {
    let mut max = 0.001f32;
    for error in errors {
        let positive = error.abs();
        if positive == 0.0 {
            continue;
        }
        let scale = 10f64.powi(positive.log10().floor() as i32);
        max = max.max(((positive / scale).ceil() * scale) as f32);
    }
    let mut counts = vec![0; HISTOGRAM_BINS];
    for error in errors {
        let t = (*error as f32 + max) / (2.0 * max);
        let bin = ((t * HISTOGRAM_BINS as f32) as i64).clamp(0, HISTOGRAM_BINS as i64 - 1);
        counts[bin as usize] += 1;
    }
    (counts, max)
}

fn java_float(value: f32) -> String {
    let text = format_number(f64::from(value), 6);
    if text.contains('.') {
        text
    } else {
        format!("{text}.0")
    }
}

fn paint_histogram(ui: &mut Ui, theme: &Theme, errors: &[f64], size: egui::Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
    let (labels_height, margin) = (20.0, 20.0);
    let (counts, max) = histogram(errors);
    let max_count = counts.iter().copied().max().unwrap_or(0);
    let plot_bottom = rect.max.y - labels_height;
    let unit =
        if max_count == 0 { 0.0 } else { ((rect.height() - labels_height) / max_count as f32).floor().min(60.0) };
    let width = rect.width() - 2.0 * margin;
    let delta = width / HISTOGRAM_BINS as f32;
    let bars = color(theme.saturated);
    for (i, count) in counts.iter().enumerate() {
        let left = rect.min.x + margin + (i as f32 * delta).trunc();
        let right = rect.min.x + margin + ((i + 1) as f32 * delta).trunc();
        let height = *count as f32 * unit;
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(left, plot_bottom - height), egui::pos2(right, plot_bottom)),
            0.0,
            bars,
        );
    }
    let line = Stroke::new(1.0, color(theme.divider_dark));
    painter.line_segment([egui::pos2(rect.center().x, rect.min.y), egui::pos2(rect.center().x, plot_bottom)], line);
    painter.line_segment(
        [egui::pos2(rect.min.x + margin, plot_bottom), egui::pos2(rect.max.x - margin, plot_bottom)],
        line,
    );
    if !errors.is_empty() {
        for tick in [0.0, -max, max] {
            let t = (tick + max) / (2.0 * max);
            painter.text(
                egui::pos2(rect.min.x + margin + t * width, plot_bottom + 2.0),
                egui::Align2::CENTER_TOP,
                java_float(tick),
                egui::FontId::proportional(11.0),
                color(theme.text_neutral),
            );
        }
    }
}

// ---- window ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationOutcome {
    Open,
    /// Close, applying the measured standard deviation if there is one.
    Done,
    Cancel,
}

fn throw_lines(throw: &EnderEyeThrow, display: AngleAdjustmentDisplayType, i18n: &I18n) -> String {
    let angle = i18n.get("angle", &[]).unwrap_or_else(|_| "Angle".to_owned());
    if throw.correction_increments == 0 {
        format!("{angle}: {:.2}\n", throw.horizontal_angle())
    } else if display == AngleAdjustmentDisplayType::Increments {
        format!("{angle}: {:.3} {:+}\n", throw.horizontal_angle_without_correction, throw.correction_increments)
    } else {
        format!("{angle}: {:.3} {:+.3}\n", throw.horizontal_angle_without_correction, throw.correction)
    }
}

/// The text of the error column.
pub fn error_text(snapshot: &CalibrationSnapshot, display: AngleAdjustmentDisplayType, i18n: &I18n) -> String {
    let error_label = i18n.get("error", &[]).unwrap_or_else(|_| "Error".to_owned());
    let mut text = String::new();
    for (i, throw) in snapshot.throws.iter().enumerate() {
        text += &throw_lines(throw, display, i18n);
        if snapshot.stronghold_determined {
            if let Some(error) = snapshot.errors.get(i) {
                text += &format!("{error_label}: {error:.4}\n");
            }
        }
    }
    text
}

impl CalibrationSession {
    pub fn show(
        &self,
        ui: &mut Ui,
        i18n: &I18n,
        theme: &Theme,
        preferences: &Preferences,
    ) -> (CalibrationOutcome, Option<f64>) {
        let snapshot = self.snapshot();
        let t = |key: &str| i18n.get(key, &[]).unwrap_or_else(|_| key.to_owned());
        let mut outcome = CalibrationOutcome::Open;
        ui.vertical_centered(|ui| {
            ui.add(egui::Label::new(RichText::new(t("calibrator.explanation")).size(11.5)).wrap());
        });
        ui.separator();
        let (command, throw) = if self.manual {
            ("calibrator.command_label_manual", "calibrator.throw_label_manual")
        } else {
            ("calibrator.command_label", "calibrator.throw_label")
        };
        let stage = snapshot.stage();
        for (i, key) in [command, throw, "calibrator.measure_label"].into_iter().enumerate() {
            let c = if i == stage { theme.text_slightly_weak } else { theme.text_weak };
            ui.vertical_centered(|ui| {
                ui.add(egui::Label::new(RichText::new(t(key)).color(color(c))).wrap());
            });
            ui.add_space(4.0);
        }
        if let Some(error) = &snapshot.typing_error {
            ui.colored_label(Color32::from_rgb(0xCC, 0x6E, 0x72), error);
        }
        ui.separator();
        let decimals = self.kind.decimals();
        ui.horizontal(|ui| {
            let text = error_text(&snapshot, preferences.angle_adjustment_display_type, i18n);
            egui::Frame::new().stroke(Stroke::new(1.0, color(theme.divider))).inner_margin(4.0).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("calibration-errors").max_height(190.0).show(ui, |ui| {
                    ui.set_width(130.0);
                    ui.label(RichText::new(text).size(11.0));
                });
            });
            let histogram_width = (ui.available_width() - 170.0).max(150.0);
            paint_histogram(
                ui,
                theme,
                if snapshot.stronghold_determined { &snapshot.errors } else { &[] },
                egui::vec2(histogram_width, 200.0),
            );
            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                ui.set_width(150.0);
                ui.label(t("calibrator.l1"));
                let std_text = if snapshot.stronghold_determined {
                    format!("{:.*}", decimals, snapshot.std)
                } else {
                    "-".to_owned()
                };
                ui.label(RichText::new(std_text).size(15.0));
                ui.label(t("calibrator.confidence_interval"));
                let interval = snapshot
                    .stronghold_determined
                    .then(|| confidence_interval(snapshot.std, snapshot.throws.len()))
                    .flatten()
                    .map_or_else(|| "(-, -)".to_owned(), |(lo, hi)| format!("({lo:.decimals$}, {hi:.decimals$})"));
                ui.label(RichText::new(interval).size(13.0));
                ui.add_space(8.0);
                if ui.button(t("calibrator.done")).clicked() {
                    outcome = CalibrationOutcome::Done;
                }
            });
        });
        let std = snapshot.stronghold_determined.then_some(snapshot.std);
        (outcome, std)
    }
}

#[cfg(test)]
mod tests;
