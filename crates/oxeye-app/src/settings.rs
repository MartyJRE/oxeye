//! The settings window: a port of `gui/options/`. Every tab edits a copy of the preferences, and the caller applies
//! the copy to the model when it differs, so changes take effect as they are made.

use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui::{self, Color32, ScrollArea, Sense, Stroke, Ui};
use oxeye_core::calibration::{CalibrationMethod, SigmaTarget};
use oxeye_core::preferences::{
    AllAdvancementsToggleType, AngleAdjustmentDisplayType, AngleAdjustmentType, DefaultBoatType, MainViewType,
    PreferenceSection, Preferences, SizeSetting, StrongholdDisplayType, StrongholdModelType, MAX_HTTP_PORT,
    MIN_HTTP_PORT,
};
use oxeye_core::version::McVersion;
use oxeye_input::{CaptureResult, HotkeyAction, KeyboardListener, Platform};
use oxeye_services::i18n::{Arg, I18n, Language, SUPPORTED_LANGUAGES};
use oxeye_services::theme::{Theme, ThemeRegistry};

use crate::calibration::history::CalibrationRecord;
use crate::core::{ClipboardOutcome, InputStatus};
use crate::input::GameViewReading;
use crate::input::{hotkey_binding, hotkey_fields};
use crate::ui::color;
use crate::widgets::{
    checkbox_row, double_row, explanation, float_row, format_number, int_row, labeled, radio_row, titled_divider,
    NumberSpec,
};

const WIKI: &str = "https://github.com/Ninjabrain1/Ninjabrain-Bot/wiki";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Basic,
    Advanced,
    Theme,
    Hotkeys,
    Overlay,
    Language,
    Optional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionalTab {
    General,
    AllAdvancements,
    AngleAdjustment,
    Boat,
}

/// What the settings ask the app to do besides changing preferences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsEvent {
    Calibrate {
        manual: bool,
    },
    CreateTheme,
    EditTheme(i32),
    DeleteTheme(i32),
    SetLanguage(String),
    /// Go back to the values from before the calibration at this index of the history.
    RestoreCalibration(usize),
    OpenLogFolder,
}

/// A reset waiting for the user's confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingReset {
    Section(PreferenceSection),
    All { include_hotkeys: bool },
}

pub struct SettingsEnv<'a> {
    pub i18n: &'a I18n,
    pub themes: &'a ThemeRegistry,
    pub keyboard: Option<Arc<Mutex<KeyboardListener>>>,
    pub supports_world_reading: bool,
    pub game_view: GameViewReading,
    pub overlay_path: String,
    pub api_error: Option<String>,
    pub platform: Platform,
    pub calibrations: Vec<CalibrationRecord>,
    /// Verified-run mode can only be switched with no throws recorded.
    pub throws_recorded: bool,
    pub input_status: InputStatus,
}

impl SettingsEnv<'_> {
    pub fn t(&self, key: &str) -> String {
        self.i18n.get(key, &[]).unwrap_or_else(|_| key.to_owned())
    }

    fn t_with(&self, key: &str, args: &[Arg]) -> String {
        self.i18n.get(key, args).unwrap_or_else(|_| key.to_owned())
    }

    /// The last calibration of a σ, as shown under its field.
    fn last_calibration(&self, target: SigmaTarget) -> Option<String> {
        let record = self.calibrations.iter().rev().find(|r| r.target() == Some(target))?;
        let decimals = record.method().map_or(4, CalibrationMethod::decimals);
        let method = record.method().map_or_else(String::new, |m| self.t(&format!("calibrator.method.{}", m.id())));
        Some(self.t_with(
            "settings.last_calibration",
            &[
                record.date().into(),
                method.into(),
                format!("{:.decimals$}", record.sigma).into(),
                Arg::Int(record.throws as i64),
            ],
        ))
    }

    /// One line of the calibration history: the date, the σ it set and what it replaced.
    fn history_entry_text(&self, record: &CalibrationRecord) -> String {
        let decimals = record.method().map_or(4, CalibrationMethod::decimals);
        let method = record.method().map_or_else(String::new, |m| self.t(&format!("calibrator.method.{}", m.id())));
        let sigma = format!("{:.decimals$}", record.sigma);
        let mut text = match record.previous_sigma {
            Some(previous) => self.t_with(
                "settings.calibration_history_entry",
                &[record.date().into(), method.into(), sigma.into(), format!("{previous:.decimals$}").into()],
            ),
            None => self.t_with(
                "settings.calibration_history_entry_without_previous",
                &[record.date().into(), method.into(), sigma.into()],
            ),
        };
        if let (Some(now), Some(before)) = (record.crosshair_correction, record.previous_crosshair_correction) {
            text.push_str(&self.t_with(
                "settings.calibration_history_crosshair",
                &[format!("{now:.4}").into(), format!("{before:.4}").into()],
            ));
        }
        text
    }

    fn show_last_calibration(&self, ui: &mut Ui, target: SigmaTarget) {
        if let Some(text) = self.last_calibration(target) {
            explanation(ui, &text);
        }
    }
}

pub struct SettingsWindow {
    pub tab: Tab,
    pub optional_tab: OptionalTab,
    capture: Option<(HotkeyAction, Receiver<CaptureResult>)>,
    pending_delete: Option<i32>,
    pending_reset: Option<PendingReset>,
    events: Vec<SettingsEvent>,
}

impl Default for SettingsWindow {
    fn default() -> Self {
        Self {
            tab: Tab::Basic,
            optional_tab: OptionalTab::General,
            capture: None,
            pending_delete: None,
            pending_reset: None,
            events: vec![],
        }
    }
}

fn spec_sigma() -> NumberSpec {
    NumberSpec::new(0.001, 1.0, 4)
}

impl SettingsWindow {
    /// Stops waiting for a key press, as closing the options frame does in Java.
    pub fn cancel_capture(&mut self, keyboard: Option<&Arc<Mutex<KeyboardListener>>>) {
        if self.capture.take().is_some() {
            if let Some(listener) = keyboard {
                listener.lock().unwrap_or_else(std::sync::PoisonError::into_inner).cancel_capture();
            }
        }
    }

    pub fn is_capturing(&self) -> bool {
        self.capture.is_some()
    }

    pub fn show(&mut self, ui: &mut Ui, env: &SettingsEnv, prefs: &mut Preferences) -> Vec<SettingsEvent> {
        self.poll_capture(ui, prefs);
        ui.horizontal_wrapped(|ui| {
            let tabs = [
                (Tab::Basic, "settings.basic"),
                (Tab::Advanced, "settings.advanced"),
                (Tab::Theme, "settings.theme"),
                (Tab::Hotkeys, "settings.keyboard_shortcuts"),
                (Tab::Overlay, "settings.overlay"),
                (Tab::Language, "settings.language"),
                (Tab::Optional, "settings.optional_features"),
            ];
            for (tab, key) in tabs {
                ui.selectable_value(&mut self.tab, tab, env.t(key));
            }
        });
        ui.separator();
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            match self.tab {
                Tab::Basic => self.basic(ui, env, prefs),
                Tab::Advanced => self.advanced(ui, env, prefs),
                Tab::Theme => self.theme(ui, env, prefs),
                Tab::Hotkeys => self.hotkeys(ui, env, prefs),
                Tab::Overlay => self.overlay(ui, env, prefs),
                Tab::Language => self.language(ui, env),
                Tab::Optional => self.optional(ui, env, prefs),
            }
            self.reset_buttons(ui, env);
        });
        self.delete_confirmation(ui, env);
        self.reset_confirmation(ui, env, prefs);
        std::mem::take(&mut self.events)
    }

    fn poll_capture(&mut self, ui: &Ui, prefs: &mut Preferences) {
        let Some((action, receiver)) = &self.capture else { return };
        let action = *action;
        match receiver.try_recv() {
            Ok(CaptureResult::Captured(binding)) => {
                let (code, modifier) = hotkey_fields(prefs, action);
                (*code, *modifier) = (binding.code, binding.modifier);
                self.capture = None;
            }
            Ok(CaptureResult::Cleared) => {
                let (code, modifier) = hotkey_fields(prefs, action);
                (*code, *modifier) = (-1, -1);
                self.capture = None;
            }
            Ok(CaptureResult::Cancelled) | Err(TryRecvError::Disconnected) => self.capture = None,
            Err(TryRecvError::Empty) => ui.ctx().request_repaint_after(Duration::from_millis(50)),
        }
    }

    fn hotkey_row(
        &mut self,
        ui: &mut Ui,
        env: &SettingsEnv,
        text: &str,
        action: HotkeyAction,
        prefs: &Preferences,
        enabled: bool,
    ) {
        let capturing = matches!(&self.capture, Some((a, _)) if *a == action);
        let binding = hotkey_binding(prefs, action);
        let button_text = if capturing {
            "...".to_owned()
        } else {
            binding.display_text(env.platform).unwrap_or_else(|| env.t("settings.not_in_use"))
        };
        let mut clicked = false;
        labeled(ui, text, enabled, 140.0, |ui, _| {
            clicked = ui.add_sized([128.0, 22.0], egui::Button::new(button_text)).clicked();
        });
        if clicked && !capturing {
            if let Some(listener) = &env.keyboard {
                let receiver = listener.lock().unwrap_or_else(std::sync::PoisonError::into_inner).begin_capture();
                self.capture = Some((action, receiver));
            }
        }
    }

    fn hotkeys_visible(env: &SettingsEnv) -> bool {
        env.keyboard.is_some()
    }

    // ---- basic ----

    fn basic(&mut self, ui: &mut Ui, env: &SettingsEnv, p: &mut Preferences) {
        verified_run_mode_row(ui, env, p);
        ui.separator();
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            checkbox_row(ui, &env.t("settings.show_nether_coordinates"), &mut p.show_nether_coords, true, None);
            checkbox_row(ui, &env.t("settings.auto_reset"), &mut p.auto_reset, true, None);
            let auto_reset = p.auto_reset;
            int_row(ui, &env.t("settings.auto_reset_minutes"), &mut p.auto_reset_minutes, 1, 120, auto_reset);
            if env.supports_world_reading {
                checkbox_row(
                    ui,
                    &env.t("settings.auto_reset_when_world_is_reset"),
                    &mut p.auto_reset_when_changing_instance,
                    true,
                    None,
                );
            }
            checkbox_row(ui, &env.t("settings.always_on_top"), &mut p.always_on_top, true, None);
            checkbox_row(ui, &env.t("settings.translucent_window"), &mut p.translucent, true, None);
            checkbox_row(
                ui,
                &env.t("settings.notify_when_a_new_version_is_available"),
                &mut p.check_for_updates,
                true,
                None,
            );

            let ui = &mut cols[1];
            radio_row(
                ui,
                &env.t("settings.display_stronghold_location_using"),
                &mut p.stronghold_display_type,
                &[
                    (StrongholdDisplayType::FourFour, "(4, 4)".to_owned()),
                    (StrongholdDisplayType::EightEight, "(8, 8)".to_owned()),
                    (StrongholdDisplayType::Chunk, env.t("chunk")),
                ],
                false,
                true,
            );
            radio_row(
                ui,
                &env.t("settings.view_type"),
                &mut p.view,
                &[(MainViewType::Basic, env.t("basic")), (MainViewType::Detailed, env.t("detailed"))],
                false,
                true,
            );
            radio_row(
                ui,
                &env.t("settings.window_size"),
                &mut p.size,
                &[
                    (SizeSetting::Small, env.t("small")),
                    (SizeSetting::Medium, env.t("medium")),
                    (SizeSetting::Large, env.t("large")),
                ],
                false,
                true,
            );
            radio_row(
                ui,
                &env.t("settings.mc_version"),
                &mut p.mc_version,
                &[
                    (McVersion::Pre119, env.t("settings.mc_version.1")),
                    (McVersion::Post119, env.t("settings.mc_version.2")),
                ],
                false,
                true,
            );
        });
    }

    // ---- advanced ----

    fn advanced(&mut self, ui: &mut Ui, env: &SettingsEnv, p: &mut Preferences) {
        let mut calibrate = None;
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            float_row(ui, &env.t("settings.standard_deviation"), &mut p.sigma, spec_sigma(), true);
            env.show_last_calibration(ui, SigmaTarget::Sigma);
            if ui.button(env.t("settings.calibrate_standard_deviation")).clicked() {
                calibrate = Some(false);
            }
            float_row(ui, &env.t("settings.standard_deviation_manual"), &mut p.sigma_manual, spec_sigma(), true);
            env.show_last_calibration(ui, SigmaTarget::SigmaManual);
            if ui.button(env.t("settings.calibrate_standard_deviation_manual")).clicked() {
                calibrate = Some(true);
            }
            checkbox_row(ui, &env.t("settings.enable_standard_deviation_toggle"), &mut p.use_alt_std, true, None);
            float_row(ui, &env.t("settings.alt_standard_deviation"), &mut p.sigma_alt, spec_sigma(), p.use_alt_std);
            env.show_last_calibration(ui, SigmaTarget::SigmaAlt);
            if Self::hotkeys_visible(env) {
                let enabled = p.use_alt_std;
                self.hotkey_row(ui, env, &env.t("settings.alt_std_on_last_angle"), HotkeyAction::AltStd, p, enabled);
            }
            let models = [
                (StrongholdModelType::Classic, env.t("settings.stronghold_model.classic")),
                (StrongholdModelType::Robust, env.t("settings.stronghold_model.robust")),
            ];
            let free = !p.verified_run_mode;
            radio_row(ui, &env.t("settings.stronghold_model"), &mut p.stronghold_model, &models, false, free);
            explanation(ui, &env.t("settings.stronghold_model_explanation"));
            forced_note(ui, env, free);
            checkbox_row(ui, &env.t("settings.sigma_by_view"), &mut p.sigma_by_view, free, None);
            explanation(ui, &env.t("settings.sigma_by_view_explanation"));
            forced_note(ui, env, free);
            let zoomed = free && p.sigma_by_view;
            float_row(ui, &env.t("settings.standard_deviation_zoomed"), &mut p.sigma_zoomed, spec_sigma(), zoomed);
            env.show_last_calibration(ui, SigmaTarget::SigmaZoomed);

            let ui = &mut cols[1];
            double_row(
                ui,
                &env.t("settings.crosshair_correction"),
                &mut p.crosshair_correction,
                NumberSpec::new(-1.0, 1.0, 4),
                true,
            );
            checkbox_row(ui, &env.t("settings.show_angle_errors"), &mut p.show_angle_errors, true, None);
            checkbox_row(ui, &env.t("settings.color_negative_coords"), &mut p.color_code_negative_coords, true, None);
            checkbox_row(
                ui,
                &env.t("settings.use_advanced_stronghold_statistics"),
                &mut p.use_adv_statistics,
                true,
                None,
            );
            checkbox_row(
                ui,
                &env.t("settings.use_alternative_clipboard_reader"),
                &mut p.alt_clipboard_reader,
                true,
                None,
            );
            checkbox_row(
                ui,
                &env.t("settings.enable_api"),
                &mut p.enable_http_server,
                true,
                Some(&format!("{WIKI}/API")),
            );
            let api_enabled = p.enable_http_server;
            int_row(ui, &env.t("settings.api_port"), &mut p.http_port, MIN_HTTP_PORT, MAX_HTTP_PORT, api_enabled);
            if let Some(error) = &env.api_error {
                ui.colored_label(Color32::from_rgb(0xCC, 0x6E, 0x72), error);
            }
            checkbox_row(ui, &env.t("settings.api_local_only"), &mut p.api_local_only, api_enabled, None);
            explanation(ui, &env.t("settings.api_local_only_explanation"));
            let control = api_enabled && !p.verified_run_mode;
            checkbox_row(ui, &env.t("settings.api_allow_control"), &mut p.api_allow_control, control, None);
            forced_note(ui, env, !p.verified_run_mode);
            checkbox_row(ui, &env.t("settings.save_state"), &mut p.save_state, true, None);
        });
        self.calibration_history(ui, env);
        self.input_status(ui, env);
        if let Some(manual) = calibrate {
            self.events.push(SettingsEvent::Calibrate { manual });
        }
    }

    fn input_status(&mut self, ui: &mut Ui, env: &SettingsEnv) {
        ui.add_space(6.0);
        titled_divider(ui, &env.t("settings.input_status"));
        let clipboard = match &env.input_status.last_clipboard {
            None => env.t("settings.input_status.no_f3c"),
            Some((when, outcome)) => {
                let key = match outcome {
                    ClipboardOutcome::ThrowAdded => "settings.input_status.throw_added",
                    ClipboardOutcome::NoThrow => "settings.input_status.no_throw",
                    ClipboardOutcome::Locked => "settings.input_status.locked",
                };
                env.t_with(key, &[Arg::Int(when.elapsed().as_secs() as i64)])
            }
        };
        explanation(ui, &clipboard);
        let instance = match &env.input_status.instance {
            Some(dir) => env.t_with("settings.input_status.instance", &[Arg::from(dir.display().to_string())]),
            None => env.t("settings.input_status.no_instance"),
        };
        explanation(ui, &instance);
        if env.keyboard.is_none() {
            explanation(ui, &env.t("settings.input_status.no_hook"));
        }
        if ui.button(env.t("settings.open_log_folder")).clicked() {
            self.events.push(SettingsEvent::OpenLogFolder);
        }
        ui.ctx().request_repaint_after(Duration::from_secs(1));
    }

    // ---- theme ----

    fn theme(&mut self, ui: &mut Ui, env: &SettingsEnv, p: &mut Preferences) {
        titled_divider(ui, &env.t("settings.theme.defaultThemes"));
        let standard: Vec<&Theme> = env.themes.standard_themes().iter().collect();
        for row in standard.chunks(3) {
            ui.columns(3, |cols| {
                for (col, theme) in cols.iter_mut().zip(row) {
                    if theme_card(col, theme, p.theme == theme.uid).clicked() {
                        p.theme = theme.uid;
                    }
                }
            });
        }
        ui.add_space(6.0);
        titled_divider(ui, &env.t("settings.theme.customThemes"));
        let custom = env.themes.custom_themes();
        for row in custom.chunks(3) {
            ui.columns(3, |cols| {
                for (col, custom) in cols.iter_mut().zip(row) {
                    let theme = custom.theme();
                    if theme_card(col, theme, p.theme == theme.uid).clicked() {
                        p.theme = theme.uid;
                    }
                    col.horizontal(|ui| {
                        if ui.button("Edit").clicked() {
                            self.events.push(SettingsEvent::EditTheme(theme.uid));
                        }
                        if ui.button("Delete").clicked() {
                            self.pending_delete = Some(theme.uid);
                        }
                    });
                }
            });
        }
        ui.add_space(6.0);
        if ui.button(env.t("settings.theme.createNew")).clicked() {
            self.events.push(SettingsEvent::CreateTheme);
        }
    }

    /// The section the open tab shows; the language tab has nothing to reset.
    fn section(&self) -> Option<PreferenceSection> {
        Some(match self.tab {
            Tab::Basic => PreferenceSection::Basic,
            Tab::Advanced => PreferenceSection::Advanced,
            Tab::Theme => PreferenceSection::Theme,
            Tab::Hotkeys => PreferenceSection::Hotkeys,
            Tab::Overlay => PreferenceSection::Overlay,
            Tab::Language => return None,
            Tab::Optional => match self.optional_tab {
                OptionalTab::General => PreferenceSection::Information,
                OptionalTab::AllAdvancements => PreferenceSection::AllAdvancements,
                OptionalTab::AngleAdjustment => PreferenceSection::AngleAdjustment,
                OptionalTab::Boat => PreferenceSection::Boat,
            },
        })
    }

    fn reset_buttons(&mut self, ui: &mut Ui, env: &SettingsEnv) {
        ui.add_space(10.0);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if let Some(section) = self.section() {
                if ui.button(env.t("settings.reset_section")).clicked() {
                    self.pending_reset = Some(PendingReset::Section(section));
                }
            }
            if ui.button(env.t("settings.reset_all")).clicked() {
                self.pending_reset = Some(PendingReset::All { include_hotkeys: false });
            }
        });
    }

    fn reset_confirmation(&mut self, ui: &mut Ui, env: &SettingsEnv, prefs: &mut Preferences) {
        let Some(pending) = self.pending_reset else { return };
        let mut decision = None;
        egui::Modal::new(egui::Id::unique("reset-settings")).show(ui.ctx(), |ui| {
            match pending {
                PendingReset::Section(_) => {
                    ui.heading(env.t("settings.reset_section"));
                    ui.label(env.t("settings.reset_section_confirm"));
                }
                PendingReset::All { mut include_hotkeys } => {
                    ui.heading(env.t("settings.reset_all"));
                    ui.label(env.t("settings.reset_all_confirm"));
                    ui.checkbox(&mut include_hotkeys, env.t("settings.reset_all_hotkeys"));
                    self.pending_reset = Some(PendingReset::All { include_hotkeys });
                }
            }
            ui.horizontal(|ui| {
                if ui.button(env.t("settings.reset_confirm")).clicked() {
                    decision = Some(true);
                }
                if ui.button(env.t("calibrator.cancel")).clicked() {
                    decision = Some(false);
                }
            });
        });
        match (decision, self.pending_reset) {
            (Some(true), Some(PendingReset::Section(section))) => prefs.reset_section(section),
            (Some(true), Some(PendingReset::All { include_hotkeys })) => prefs.reset_all(include_hotkeys),
            _ => {}
        }
        if decision.is_some() {
            self.pending_reset = None;
        }
    }

    /// Past calibrations of each σ with a button that goes back to the values from before one.
    fn calibration_history(&mut self, ui: &mut Ui, env: &SettingsEnv) {
        if env.calibrations.is_empty() {
            return;
        }
        titled_divider(ui, &env.t("settings.calibration_history"));
        let targets = [
            (SigmaTarget::Sigma, "settings.standard_deviation"),
            (SigmaTarget::SigmaManual, "settings.standard_deviation_manual"),
            (SigmaTarget::SigmaAlt, "settings.alt_standard_deviation"),
            (SigmaTarget::SigmaZoomed, "settings.standard_deviation_zoomed"),
            (SigmaTarget::SigmaBoat, "settings.boat_standard_deviation"),
        ];
        for (target, key) in targets {
            let entries: Vec<_> =
                env.calibrations.iter().enumerate().filter(|(_, r)| r.target() == Some(target)).rev().collect();
            if entries.is_empty() {
                continue;
            }
            egui::CollapsingHeader::new(env.t(key).trim_end_matches(':').to_owned())
                .id_salt(("calibration-history", target.key()))
                .show(ui, |ui| {
                    for (index, record) in entries {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(env.history_entry_text(record));
                            let restorable = record.previous_sigma.is_some();
                            let button = ui.add_enabled(restorable, egui::Button::new(env.t("settings.restore")));
                            if button.clicked() {
                                self.events.push(SettingsEvent::RestoreCalibration(index));
                            }
                        });
                    }
                });
        }
    }

    fn delete_confirmation(&mut self, ui: &mut Ui, env: &SettingsEnv) {
        let Some(uid) = self.pending_delete else { return };
        let Some(custom) = env.themes.get_custom(uid) else {
            self.pending_delete = None;
            return;
        };
        let mut decision = None;
        egui::Modal::new(egui::Id::unique("delete-theme")).show(ui.ctx(), |ui| {
            ui.heading(env.t("settings.theme.deletetheme"));
            ui.label(env.t_with("settings.theme.areyousure", &[Arg::from(custom.name())]));
            ui.horizontal(|ui| {
                if ui.button("Yes").clicked() {
                    decision = Some(true);
                }
                if ui.button("No").clicked() {
                    decision = Some(false);
                }
            });
        });
        match decision {
            Some(true) => {
                self.events.push(SettingsEvent::DeleteTheme(uid));
                self.pending_delete = None;
            }
            Some(false) => self.pending_delete = None,
            None => {}
        }
    }

    // ---- hotkeys ----

    fn hotkeys(&mut self, ui: &mut Ui, env: &SettingsEnv, p: &mut Preferences) {
        if !Self::hotkeys_visible(env) {
            ui.label("Global hotkeys are not available on this system.");
            return;
        }
        let rows = [
            ("settings.up_001_to_last_angle", HotkeyAction::Increment),
            ("settings.down_001_to_last_angle", HotkeyAction::Decrement),
            ("reset", HotkeyAction::Reset),
            ("undo", HotkeyAction::Undo),
            ("redo", HotkeyAction::Redo),
            ("lock", HotkeyAction::Lock),
            ("hide_show_window", HotkeyAction::Minimize),
            ("settings.toggle_ignore_last_throw", HotkeyAction::ToggleIgnoreLastThrow),
            ("settings.keep_only_most_recent_throw", HotkeyAction::KeepOnlyMostRecentThrow),
        ];
        // Ninjabrain Bot 1.5.2 has none of the hotkeys below the reset/undo/lock group.
        let free = !p.verified_run_mode;
        for (key, action) in rows {
            let in_ninjabrain = oxeye_input::model_hotkey(action).is_none_or(|h| h.in_ninjabrain_1_5_2());
            self.hotkey_row(ui, env, &env.t(key), action, p, in_ninjabrain || free);
        }
        forced_note(ui, env, free);
        titled_divider(ui, &env.t("settings.adjustment_hotkeys"));
        forced_note(ui, env, free);
        int_row(ui, &env.t("settings.adjustment_multiple"), &mut p.adjustment_multiple, 2, 100, free);
        let multiple = p.adjustment_multiple;
        self.hotkey_row(
            ui,
            env,
            &env.t_with("settings.up_n_to_last_angle", &[Arg::Int(i64::from(multiple))]),
            HotkeyAction::IncrementByN,
            p,
            free,
        );
        self.hotkey_row(
            ui,
            env,
            &env.t_with("settings.down_n_to_last_angle", &[Arg::Int(i64::from(multiple))]),
            HotkeyAction::DecrementByN,
            p,
            free,
        );
        checkbox_row(ui, &env.t("settings.half_step_hotkeys"), &mut p.half_step_hotkeys, free, None);
        let half = free && p.half_step_hotkeys;
        self.hotkey_row(ui, env, &env.t("settings.up_half_to_last_angle"), HotkeyAction::HalfIncrement, p, half);
        self.hotkey_row(ui, env, &env.t("settings.down_half_to_last_angle"), HotkeyAction::HalfDecrement, p, half);
    }

    // ---- overlay ----

    fn overlay(&mut self, ui: &mut Ui, env: &SettingsEnv, p: &mut Preferences) {
        let overlay_label = explanation(ui, &env.t("settings.overlay_explanation"));
        let mut path = env.overlay_path.clone();
        ui.add(egui::TextEdit::singleline(&mut path).desired_width(f32::INFINITY)).labelled_by(overlay_label.id);
        ui.add_space(6.0);
        checkbox_row(ui, &env.t("settings.overlay_enable"), &mut p.use_overlay, true, None);
        checkbox_row(ui, &env.t("settings.overlay_hide_idle"), &mut p.overlay_hide_when_idle, true, None);
        checkbox_row(ui, &env.t("settings.overlay_hide_locked"), &mut p.overlay_hide_when_locked, true, None);
        checkbox_row(ui, &env.t("settings.overlay_auto_hide"), &mut p.overlay_auto_hide, true, None);
        let auto_hide = p.overlay_auto_hide;
        float_row(
            ui,
            &env.t("settings.overlay_auto_hide_duration"),
            &mut p.overlay_hide_delay,
            NumberSpec::new(1.0, 3600.0, 4),
            auto_hide,
        );
    }

    // ---- language ----

    fn language(&mut self, ui: &mut Ui, env: &SettingsEnv) {
        let current = env.i18n.language();
        let mut chosen = current;
        for language in SUPPORTED_LANGUAGES {
            ui.radio_value(&mut chosen, language, language_name(language));
        }
        if chosen != current {
            self.events.push(SettingsEvent::SetLanguage(chosen.tag.to_owned()));
        }
    }

    // ---- optional features ----

    fn optional(&mut self, ui: &mut Ui, env: &SettingsEnv, p: &mut Preferences) {
        ui.horizontal(|ui| {
            for (tab, key) in [
                (OptionalTab::General, "settings.general"),
                (OptionalTab::AllAdvancements, "settings.all_advancements"),
                (OptionalTab::AngleAdjustment, "settings.angle_adjustment"),
                (OptionalTab::Boat, "settings.boat_eye"),
            ] {
                ui.selectable_value(&mut self.optional_tab, tab, env.t(key));
            }
        });
        ui.add_space(4.0);
        match self.optional_tab {
            OptionalTab::General => {
                checkbox_row(ui, &env.t("settings.show_angle_updates"), &mut p.show_angle_updates, true, None);
                titled_divider(ui, "Information messages");
                checkbox_row(
                    ui,
                    &env.t("settings.information.enable_mismeasure_warning"),
                    &mut p.information_mismeasure_enabled,
                    true,
                    None,
                );
                checkbox_row(
                    ui,
                    &env.t("settings.information.enable_portal_linking_warning"),
                    &mut p.information_portal_linking_enabled,
                    true,
                    None,
                );
                checkbox_row(
                    ui,
                    &env.t("settings.information.enable_combined_certainty_information"),
                    &mut p.information_combined_certainty_enabled,
                    true,
                    None,
                );
                checkbox_row(
                    ui,
                    &env.t("settings.information.enable_direction_help_information"),
                    &mut p.information_direction_help_enabled,
                    true,
                    None,
                );
            }
            OptionalTab::AllAdvancements => self.all_advancements(ui, env, p),
            OptionalTab::AngleAdjustment => angle_adjustment(ui, env, p),
            OptionalTab::Boat => self.boat(ui, env, p),
        }
    }

    fn all_advancements(&mut self, ui: &mut Ui, env: &SettingsEnv, p: &mut Preferences) {
        explanation(ui, &env.t("settings.all_advancements.explanation"));
        for key in [
            "settings.all_advancements.spawn_coords",
            "settings.all_advancements.monument_coords",
            "settings.all_advancements.outpost_coords",
        ] {
            explanation(ui, &format!("  \u{2022} {}", env.t(key)));
        }
        ui.add_space(4.0);
        checkbox_row(ui, &env.t("settings.enable_all_advancements_mode"), &mut p.all_advancements, true, None);
        let aa = p.all_advancements;
        checkbox_row(
            ui,
            &env.t("settings.enable_120plus_all_advancements_mode"),
            &mut p.one_dot_twenty_plus_aa,
            aa,
            Some(&format!("{WIKI}/All-advancements-mode-with-Minecraft-version-1.20-and-later")),
        );
        radio_row(
            ui,
            &env.t("settings.all_advancements.switch_type"),
            &mut p.all_advancements_toggle_type,
            &[
                (AllAdvancementsToggleType::Automatic, env.t("settings.all_advancements.automatic")),
                (AllAdvancementsToggleType::Hotkey, env.t("settings.all_advancements.hotkey")),
            ],
            true,
            aa,
        );
        if Self::hotkeys_visible(env) {
            let enabled = aa && p.all_advancements_toggle_type == AllAdvancementsToggleType::Hotkey;
            self.hotkey_row(
                ui,
                env,
                &env.t("settings.all_advancements.toggle_aa_mode_hotkey"),
                HotkeyAction::ToggleAllAdvancementsMode,
                p,
                enabled,
            );
        }
    }

    fn boat(&mut self, ui: &mut Ui, env: &SettingsEnv, p: &mut Preferences) {
        checkbox_row(
            ui,
            &env.t("settings.use_precise_angle"),
            &mut p.use_precise_angle,
            true,
            Some(&format!("{WIKI}/Boat-measurements")),
        );
        let on = p.use_precise_angle;
        float_row(
            ui,
            &env.t("settings.sensitivityManual"),
            &mut p.sensitivity_manual,
            NumberSpec::new(0.0, 1.0, 10).wide(),
            on,
        );
        double_row(
            ui,
            &env.t("settings.sensitivityAutomatic"),
            &mut p.sensitivity_automatic,
            NumberSpec::new(0.0, 1.0, 10).wide(),
            on,
        );
        if Self::hotkeys_visible(env) {
            self.hotkey_row(ui, env, &env.t("settings.enter_boat"), HotkeyAction::Boat, p, on);
            self.hotkey_row(ui, env, &env.t("settings.boat_eye.mod_360"), HotkeyAction::Mod360, p, on);
        }
        radio_row(
            ui,
            &env.t("settings.boat_eye.default_boat_type"),
            &mut p.default_boat_type,
            &[
                (DefaultBoatType::Gray, env.t("settings.boat_eye.gray_boat")),
                (DefaultBoatType::Blue, env.t("settings.boat_eye.blue_boat")),
                (DefaultBoatType::Green, env.t("settings.boat_eye.green_boat")),
            ],
            true,
            on,
        );
        float_row(ui, &env.t("settings.boat_error"), &mut p.boat_error_limit, NumberSpec::new(0.0, 0.7, 2), on);
        float_row(
            ui,
            &env.t("settings.boat_standard_deviation"),
            &mut p.sigma_boat,
            NumberSpec::new(0.0001, 1.0, 5),
            on,
        );
        env.show_last_calibration(ui, SigmaTarget::SigmaBoat);
    }
}

fn angle_adjustment(ui: &mut Ui, env: &SettingsEnv, p: &mut Preferences) {
    radio_row(
        ui,
        &env.t("settings.angle_adjustment.display_type"),
        &mut p.angle_adjustment_display_type,
        &[
            (AngleAdjustmentDisplayType::AngleChange, env.t("settings.angle_adjustment.angle_change")),
            (AngleAdjustmentDisplayType::Increments, env.t("settings.angle_adjustment.increments")),
        ],
        true,
        true,
    );
    radio_row(
        ui,
        &env.t("settings.angle_adjustment.adjustment_type"),
        &mut p.angle_adjustment_type,
        &[
            (AngleAdjustmentType::Subpixel, env.t("settings.angle_adjustment.subpixel")),
            (AngleAdjustmentType::Tall, env.t("settings.angle_adjustment.tall_resolution")),
            (AngleAdjustmentType::Custom, env.t("settings.angle_adjustment.custom_adjustment")),
        ],
        true,
        true,
    );
    match p.angle_adjustment_type {
        AngleAdjustmentType::Tall => {
            explanation(ui, &env.t("settings.tall_resolution_explanation"));
            ui.add_space(4.0);
            let free = !p.verified_run_mode;
            checkbox_row(ui, &env.t("settings.auto_detect_game_view"), &mut p.auto_detect_game_view, free, None);
            explanation(ui, &env.t("settings.auto_detect_game_view_explanation"));
            forced_note(ui, env, free);
            if free && p.auto_detect_game_view {
                explanation(ui, &detected_game_view_text(env));
                if env.game_view.view.height.is_some() && !env.game_view.exact {
                    explanation(ui, &env.t("settings.game_view_estimated"));
                }
            }
            float_row(
                ui,
                &env.t("settings.resolution_height"),
                &mut p.resolution_height,
                NumberSpec::new(1.0, 16384.0, 0),
                true,
            );
            float_row(ui, &env.t("settings.game_fov"), &mut p.game_fov, NumberSpec::new(1.0, 170.0, 1), free);
        }
        AngleAdjustmentType::Custom => {
            double_row(
                ui,
                &env.t("settings.angle_adjustment.custom_amount"),
                &mut p.custom_adjustment,
                NumberSpec::new(0.0, 1.0, 8),
                true,
            );
        }
        AngleAdjustmentType::Subpixel => {}
    }
}

/// The switch for verified-run mode, which only works with no throws recorded.
fn verified_run_mode_row(ui: &mut Ui, env: &SettingsEnv, p: &mut Preferences) {
    let switchable = !env.throws_recorded;
    checkbox_row(ui, &env.t("settings.verified_run_mode"), &mut p.verified_run_mode, switchable, None);
    explanation(ui, &env.t("settings.verified_run_mode_explanation"));
    if !switchable {
        ui.colored_label(Color32::from_rgb(0xCC, 0x6E, 0x72), env.t("settings.verified_run_mode_reset_first"));
    }
}

/// Under a control that verified-run mode switched off.
fn forced_note(ui: &mut Ui, env: &SettingsEnv, free: bool) {
    if !free {
        explanation(ui, &env.t("settings.verified_run_mode_forced"));
    }
}

fn detected_game_view_text(env: &SettingsEnv) -> String {
    let view = env.game_view.view;
    let height = view.height.map(|h| format!("{h:.0}"));
    let fov = view.fov.map(|f| format!("{}\u{b0}", format_number(f, 1)));
    match (height, fov) {
        (Some(h), Some(f)) => env.t_with("settings.game_view_detected", &[Arg::from(h), Arg::from(f)]),
        (Some(h), None) => env.t_with("settings.game_view_height_only", &[Arg::from(h)]),
        (None, Some(f)) => env.t_with("settings.game_view_fov_only", &[Arg::from(f)]),
        (None, None) => env.t("settings.game_view_not_detected"),
    }
}

/// `LanguageOption`, with English names only: the native names need CJK and Cyrillic glyphs that the bundled font
/// lacks while another language is active.
fn language_name(language: Language) -> &'static str {
    match language.tag {
        "en-US" => "English (United States)",
        "es-ES" => "Spanish (Spain)",
        "it-IT" => "Italian (Italy)",
        "ja-JP" => "Japanese (Japan)",
        "ja" => "Japanese (Ryukyuan)",
        "ko-KR" => "Korean (South Korea)",
        "pl-PL" => "Polish (Poland)",
        "pt-PT" => "Portuguese (Portugal)",
        "pt-BR" => "Portuguese (Brazil)",
        "ru-RU" => "Russian (Russia)",
        "zh-CN" => "Chinese (China)",
        "zh-TW" => "Chinese (Taiwan)",
        "fr-FR" => "French (France)",
        "uk-UA" => "Ukrainian (Ukraine)",
        "cs-CZ" => "Czech (Czechia)",
        "tr-TR" => "Turkish (Turkey)",
        other => other,
    }
}

/// `ThemePanel`: the name on the theme's own title colour over five of its colours.
fn theme_card(ui: &mut Ui, theme: &Theme, selected: bool) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 44.0), Sense::click());
    let accessible_name = if theme.name.is_empty() { "Unnamed theme" } else { &theme.name };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, accessible_name));
    let painter = ui.painter();
    let name_height = 26.0;
    let name_rect = egui::Rect::from_min_size(rect.min, egui::vec2(width, name_height));
    painter.rect_filled(name_rect, 0.0, color(theme.strongest));
    painter.text(
        name_rect.left_center() + egui::vec2(8.0, 0.0),
        egui::Align2::LEFT_CENTER,
        &theme.name,
        egui::FontId::proportional(13.0),
        color(theme.text_title),
    );
    let swatches = [theme.neutral, theme.slightly_weak, theme.strong, theme.divider, theme.divider_dark];
    let swatch_width = width / swatches.len() as f32;
    for (i, c) in swatches.into_iter().enumerate() {
        let r = egui::Rect::from_min_size(
            egui::pos2(rect.min.x + i as f32 * swatch_width, rect.min.y + name_height),
            egui::vec2(swatch_width, rect.height() - name_height),
        );
        painter.rect_filled(r, 0.0, color(c));
    }
    let stroke = if selected {
        Stroke::new(2.0, color(theme.saturated))
    } else if response.hovered() {
        Stroke::new(1.0, Color32::WHITE)
    } else {
        Stroke::new(1.0, color(theme.divider_dark))
    };
    painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
    response
}

/// Title bar text of the window.
pub fn title(i18n: &I18n) -> String {
    i18n.get("settings", &[]).unwrap_or_else(|_| "Settings".to_owned())
}

#[cfg(test)]
mod tests;
