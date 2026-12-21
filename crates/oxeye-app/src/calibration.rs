//! The guided calibration: a wizard (method, checklist, measuring, review) on top of the core's [`Calibrator`].
//!
//! While a session is measuring the core hands it all clipboard input and the angle hotkeys. A worker thread feeds
//! the calibrator and performs the keystrokes it asks for (teleport commands typed into Minecraft), because typing
//! takes seconds and must not block the window or the clipboard thread.

pub mod history;
pub mod preflight;
mod wizard;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eframe::egui::{self, Sense, Stroke, Ui};
use oxeye_core::calibration::CalibrationMethod;
use oxeye_core::endereye::EnderEyeThrow;
use oxeye_core::model::datastate::calibrator::{
    Calibrator, CalibratorStep, ThrowRejection, ThrowValidation, KEY_PRESS_DELAY_MS,
};
use oxeye_core::preferences::Preferences;
use oxeye_core::settings::CalculatorSettings;
use oxeye_input::windows_hook::hold_keyboard;
use oxeye_input::{ClipboardInput, GameKey, KeyPresser};
use oxeye_services::theme::Theme;

use crate::core::CalibrationInput;
use crate::ui::color;
use crate::widgets::format_number;
pub use wizard::{CalibrationWizard, SaveRequest, WizardEnv, WizardOutcome, WizardStep};

pub const HISTOGRAM_BINS: usize = 11;
const MAX_LOGGED_REJECTIONS: usize = 20;

/// Performs the keystrokes of a [`CalibratorStep`].
pub trait KeyTyper: Send {
    fn perform(&mut self, step: &CalibratorStep) -> Result<(), String>;

    /// Called before and after a series of steps.
    fn set_typing(&mut self, _typing: bool) {}
}

pub struct SystemTyper(KeyPresser);

impl SystemTyper {
    /// `open_command` is the key bound to Minecraft's "Open Command".
    pub fn new(open_command: GameKey) -> Result<Self, String> {
        KeyPresser::new(open_command).map(Self)
    }
}

impl KeyTyper for SystemTyper {
    fn set_typing(&mut self, typing: bool) {
        hold_keyboard(typing);
    }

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

/// How a measuring session is set up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionConfig {
    pub method: CalibrationMethod,
    pub manual: bool,
    pub validation: Option<ThrowValidation>,
}

/// What the dialog shows, copied out of the worker's calibrator.
#[derive(Debug, Clone, Default)]
pub struct CalibrationSnapshot {
    pub ready_to_calibrate: bool,
    pub stronghold_determined: bool,
    /// One per throw once the stronghold is determined, otherwise empty.
    pub errors: Vec<f64>,
    pub throws: Vec<EnderEyeThrow>,
    /// A stable id per throw, so choices about a throw survive removing another.
    pub ids: Vec<u64>,
    /// Recent rejected measurements, oldest first.
    pub rejections: Vec<ThrowRejection>,
    /// Set when the latest measurement was rejected.
    pub last_rejection: Option<ThrowRejection>,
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
    sender: Sender<CalibrationInput>,
    config: SessionConfig,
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
    /// Starts the worker. Feed it through the returned sender, which the core holds while measuring.
    pub fn start(
        config: SessionConfig,
        preferences: &Preferences,
        typer: Result<Box<dyn KeyTyper>, String>,
        wake: Box<dyn Fn() + Send>,
    ) -> (Self, Sender<CalibrationInput>) {
        let snapshot = Arc::new(Mutex::new(CalibrationSnapshot::default()));
        let cancelled = Arc::new(AtomicBool::new(false));
        let (sender, receiver) = mpsc::channel();
        let settings = CalculatorSettings::new(preferences.use_adv_statistics, preferences.mc_version);
        let (worker_snapshot, worker_cancelled) = (snapshot.clone(), cancelled.clone());
        // The calibrator holds a non-`Send` random source, so it is built on the thread that uses it.
        std::thread::Builder::new()
            .name("calibration".into())
            .spawn(move || {
                let boat = config.method == CalibrationMethod::Boat;
                let mut calibrator = Calibrator::new(settings, boat, config.manual, random_source());
                calibrator.set_validation(config.validation);
                let worker = Worker {
                    calibrator,
                    snapshot: worker_snapshot,
                    cancelled: worker_cancelled,
                    typer,
                    wake,
                    ids: Vec::new(),
                    next_id: 0,
                    corrects_last: false,
                };
                worker.run(receiver);
            })
            .expect("failed to spawn a thread");
        (Self { snapshot, cancelled, sender: sender.clone(), config }, sender)
    }

    pub fn config(&self) -> SessionConfig {
        self.config
    }

    pub fn snapshot(&self) -> CalibrationSnapshot {
        self.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    pub fn remove_throw(&self, index: usize, preferences: &Preferences) {
        let _ = self.sender.send(CalibrationInput::RemoveThrow(index, Box::new(preferences.clone())));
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
    ids: Vec<u64>,
    next_id: u64,
    /// Whether the latest measurement is the last throw. After a rejected or removed one, a correction would hit an
    /// earlier throw.
    corrects_last: bool,
}

impl Worker {
    fn run(mut self, inputs: Receiver<CalibrationInput>) {
        if let Some(error) = self.typer.as_ref().err().cloned() {
            self.update(|s| s.typing_error = Some(error), None);
        }
        for input in inputs {
            if self.cancelled.load(Ordering::SeqCst) {
                return;
            }
            let before = self.calibrator.num_throws();
            let mut measured = false;
            let (steps, preferences) = match input {
                CalibrationInput::Clipboard(position, preferences, view) => {
                    self.calibrator.set_detected_game_view(view);
                    measured = true;
                    let steps = match position {
                        ClipboardInput::Detailed(position) => {
                            self.calibrator.on_new_detailed_player_position_inputted(&position, &preferences)
                        }
                        ClipboardInput::Limited(position) => {
                            self.calibrator.on_new_limited_player_position_inputted(&position, &preferences)
                        }
                        ClipboardInput::F3I(_) => continue,
                    };
                    (steps, preferences)
                }
                CalibrationInput::Increment(preferences) => {
                    if self.corrects_last {
                        self.calibrator.on_increment_hotkey(&preferences);
                    }
                    (Vec::new(), preferences)
                }
                CalibrationInput::Decrement(preferences) => {
                    if self.corrects_last {
                        self.calibrator.on_decrement_hotkey(&preferences);
                    }
                    (Vec::new(), preferences)
                }
                CalibrationInput::RemoveThrow(index, preferences) => {
                    self.calibrator.remove_throw(index);
                    if index < self.ids.len() && self.calibrator.num_throws() < before {
                        self.ids.remove(index);
                    }
                    self.corrects_last = false;
                    (Vec::new(), preferences)
                }
            };
            if self.calibrator.num_throws() > before {
                self.ids.push(self.next_id);
                self.next_id += 1;
            }
            let rejection = self.calibrator.last_rejection();
            if measured {
                self.corrects_last = self.calibrator.num_throws() > before;
            }
            let can_type = self.typer.is_ok();
            self.update(
                |s| {
                    if measured {
                        s.last_rejection = rejection;
                        if can_type {
                            s.typing_error = None;
                        }
                        if let Some(rejection) = rejection {
                            s.rejections.push(rejection);
                            let excess = s.rejections.len().saturating_sub(MAX_LOGGED_REJECTIONS);
                            s.rejections.drain(..excess);
                        }
                    }
                },
                Some(&preferences),
            );
            self.type_steps(&steps);
        }
    }

    fn type_steps(&mut self, steps: &[CalibratorStep]) {
        let Ok(typer) = &mut self.typer else { return };
        if steps.is_empty() {
            return;
        }
        typer.set_typing(true);
        let mut result = Ok(());
        for step in steps {
            if self.cancelled.load(Ordering::SeqCst) {
                break;
            }
            result = typer.perform(step);
            if result.is_err() {
                break;
            }
        }
        typer.set_typing(false);
        if let Err(error) = result {
            self.update(|s| s.typing_error = Some(error), None);
        }
    }

    fn update(&mut self, change: impl FnOnce(&mut CalibrationSnapshot), preferences: Option<&Preferences>) {
        {
            let mut snapshot = self.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(preferences) = preferences {
                let version = preferences.mc_version;
                snapshot.ready_to_calibrate = self.calibrator.is_ready_to_calibrate();
                snapshot.stronghold_determined = self.calibrator.is_stronghold_determined();
                snapshot.errors = self.calibrator.errors(version).unwrap_or_default();
                snapshot.throws = self.calibrator.throws().to_vec();
                snapshot.ids = self.ids.clone();
            }
            change(&mut snapshot);
        }
        (self.wake)();
    }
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

pub(crate) fn paint_histogram(ui: &mut Ui, theme: &Theme, errors: &[f64], size: egui::Vec2) {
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

#[cfg(test)]
mod tests;
