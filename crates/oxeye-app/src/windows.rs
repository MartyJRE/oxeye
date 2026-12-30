//! Secondary windows: settings, calibration, theme editor, notifications and about. Each is its own OS window.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use eframe::egui::{self, Context, Ui, ViewportBuilder, ViewportClass, ViewportCommand, ViewportId};
use oxeye_input::{GameKey, Platform};
use oxeye_services::overlay::PngFileWriter;
use oxeye_services::theme::Theme;
use oxeye_services::update_checker::VersionUrl;

use crate::assets::{self, Icons};
use crate::calibration::preflight::Detection;
use crate::calibration::{CalibrationWizard, KeyTyper, SystemTyper, WizardEnv, WizardOutcome};
use crate::diagnostics;
use crate::input::{lock, SharedCore};
use crate::settings::{self, SettingsEnv, SettingsEvent, SettingsWindow};
use crate::style::apply_theme;
use crate::theme_editor::{self, EditorEnv, EditorOutcome, SystemClipboard, ThemeEditor};
use crate::view::VERSION;

pub const UPSTREAM_URL: &str = "https://github.com/Ninjabrain1/Ninjabrain-Bot";
pub const ATTRIBUTION: &str = "oxeye: a Rust port of Ninjabrain Bot by Ninjabrain1";
pub const LICENSE_NOTICE: &str =
    "This program is free software: you can redistribute it and/or modify it under the terms of \
the GNU General Public License version 3 as published by the Free Software Foundation. It is distributed without any \
warranty, see the LICENSE file for details.";

pub const SETTINGS_SIZE: [f32; 2] = [720.0, 600.0];
/// Most translations are longer than the English texts.
pub const SETTINGS_WIDTH_TRANSLATED: f32 = 880.0;
pub const THEME_EDITOR_SIZE: [f32; 2] = [1000.0, 720.0];
pub const CALIBRATION_SIZE: [f32; 2] = [760.0, 600.0];

pub type TyperFactory = Box<dyn Fn(GameKey) -> Result<Box<dyn KeyTyper>, String>>;

/// The context for eframe. eframe only allows separate windows on a context it creates itself; on any other, egui draws
/// every window inside the main one.
pub fn egui_context() -> Context {
    let ctx = Context::default();
    ctx.set_embed_viewports(false);
    ctx
}

pub struct ChildWindows {
    core: SharedCore,
    typer_factory: TyperFactory,
    pub about: bool,
    pub settings: Option<SettingsWindow>,
    pub notifications: bool,
    pub theme_editor: Option<ThemeEditor>,
    pub calibration: Option<CalibrationWizard>,
    display_height: Option<f64>,
}

/// One frame of the settings: edits preferences through the core and returns what else was asked for.
pub fn run_settings(ui: &mut Ui, window: &mut SettingsWindow, core: &SharedCore) -> Vec<SettingsEvent> {
    let mut core = lock(core);
    let mut preferences = core.model().preferences().clone();
    let events = {
        let env = SettingsEnv {
            i18n: core.i18n(),
            themes: core.themes(),
            keyboard: core.keyboard(),
            supports_world_reading: core.supports_world_reading(),
            game_view: core.game_view(),
            overlay_path: PngFileWriter::new().path().display().to_string(),
            api_error: core.publisher_errors().into_iter().next(),
            platform: Platform::current(),
            calibrations: core.calibration_history().records().to_vec(),
            throws_recorded: !core.model().throws().is_empty(),
            input_status: core.input_status().clone(),
        };
        window.show(ui, &env, &mut preferences)
    };
    if preferences != *core.model().preferences() {
        core.update_preferences(preferences);
    }
    events
}

impl ChildWindows {
    pub fn new(core: SharedCore) -> Self {
        let typer_factory: TyperFactory =
            Box::new(|key| SystemTyper::new(key).map(|t| Box::new(t) as Box<dyn KeyTyper>));
        Self {
            core,
            typer_factory,
            about: false,
            settings: None,
            notifications: false,
            theme_editor: None,
            calibration: None,
            display_height: None,
        }
    }

    /// Replaces what types into Minecraft, which tests must not do for real.
    pub fn set_typer_factory(&mut self, factory: TyperFactory) {
        self.typer_factory = factory;
    }

    pub fn open_settings(&mut self) {
        if self.settings.is_some() {
            self.close_settings();
        } else {
            let calibrated = !lock(&self.core).calibration_history().records().is_empty();
            let tab = if calibrated { settings::Tab::Basic } else { settings::Tab::Setup };
            let mut window = SettingsWindow::default();
            window.tab = tab;
            self.settings = Some(window);
        }
    }

    fn close_settings(&mut self) {
        if let Some(mut window) = self.settings.take() {
            window.cancel_capture(lock(&self.core).keyboard().as_ref());
        }
    }

    pub fn open_notifications(&mut self) {
        self.notifications = !self.notifications;
    }

    pub fn open_about(&mut self) {
        self.about = true;
    }

    pub fn open_theme_editor(&mut self, uid: i32) {
        let core = lock(&self.core);
        if let Some(theme) = core.themes().get_custom(uid) {
            self.theme_editor = Some(ThemeEditor::new(uid, theme));
        }
    }

    /// Opens the calibration wizard and freezes the model until it closes; inputs are dropped until measuring.
    pub fn open_calibration(&mut self, ctx: &Context, manual: bool) {
        if self.calibration.is_some() {
            return;
        }
        self.display_height =
            ctx.input(|i| i.viewport().monitor_size.map(|size| f64::from(size.y * i.pixels_per_point)));
        let (sink, _discarded) = std::sync::mpsc::channel();
        lock(&self.core).start_calibration(sink);
        self.calibration = Some(CalibrationWizard::new(manual));
    }

    fn close_calibration(&mut self) {
        if self.calibration.take().is_some() {
            lock(&self.core).stop_calibration();
        }
    }

    /// What the wizard can see of the game right now.
    pub fn detection(&self) -> Detection {
        let core = lock(&self.core);
        Detection {
            reading: core.game_view(),
            display_height: self.display_height,
            boat_angle_registered: core.model().boat_data_state().boat_angle().is_some(),
        }
    }

    pub fn apply(&mut self, ctx: &Context, event: SettingsEvent) {
        match event {
            SettingsEvent::Calibrate { manual } => self.open_calibration(ctx, manual),
            SettingsEvent::CreateTheme => {
                lock(&self.core).create_custom_theme();
            }
            SettingsEvent::EditTheme(uid) => self.open_theme_editor(uid),
            SettingsEvent::DeleteTheme(uid) => {
                lock(&self.core).delete_custom_theme(uid);
                if self.theme_editor.as_ref().is_some_and(|e| e.uid() == uid) {
                    self.theme_editor = None;
                }
            }
            SettingsEvent::SetLanguage(tag) => lock(&self.core).set_language(&tag),
            SettingsEvent::OpenLogFolder => open_log_folder(),
            SettingsEvent::CopyDebugReport => {
                let report = diagnostics::report(&lock(&self.core));
                ctx.copy_text(report);
            }
            SettingsEvent::Close => {}
            SettingsEvent::RestoreCalibration(index) => {
                lock(&self.core).restore_calibration(index);
            }
        }
    }

    pub fn show(&mut self, ctx: &Context, icons: &Icons) {
        let (theme, always_on_top) = {
            let core = lock(&self.core);
            (core.theme().clone(), core.model().preferences().always_on_top)
        };
        let style = WindowStyle { theme: &theme, always_on_top };
        if self.about {
            let closed = show_window(ctx, "about", "About", [380.0, 230.0], &style, |ui| {
                ui.heading(format!("oxeye v{VERSION}"));
                ui.hyperlink_to(ATTRIBUTION, UPSTREAM_URL);
                ui.add_space(8.0);
                ui.label(LICENSE_NOTICE);
                ui.add_space(8.0);
                ui.hyperlink_to("GNU GPL v3.0", "https://www.gnu.org/licenses/gpl-3.0.html");
            });
            self.about = !closed;
        }
        self.show_settings(ctx, &style);
        self.show_notifications(ctx, &style);
        self.show_theme_editor(ctx, &style, icons);
        self.show_calibration(ctx, &style);
    }

    fn show_settings(&mut self, ctx: &Context, style: &WindowStyle) {
        let Some(window) = &mut self.settings else { return };
        let (title, wide) = {
            let core = lock(&self.core);
            (settings::title(core.i18n()), core.i18n().locale_requires_extra_space())
        };
        let core = self.core.clone();
        let mut events = Vec::new();
        let mut escape = false;
        let closed = show_window(
            ctx,
            "settings",
            &title,
            [if wide { SETTINGS_WIDTH_TRANSLATED } else { SETTINGS_SIZE[0] }, SETTINGS_SIZE[1]],
            style,
            |ui| {
                let typing = ui.ctx().memory(|m| m.focused().is_some());
                escape = !typing && !window.uses_escape() && ui.input(|i| i.key_pressed(egui::Key::Escape));
                events = run_settings(ui, window, &core);
            },
        );
        if closed || escape || events.contains(&SettingsEvent::Close) {
            self.close_settings();
        }
        for event in events {
            self.apply(ctx, event);
        }
    }

    fn show_notifications(&mut self, ctx: &Context, style: &WindowStyle) {
        if !self.notifications {
            return;
        }
        let (update, i18n_title, changelog) = {
            let core = lock(&self.core);
            let t = |key: &str| core.i18n().get(key, &[]).unwrap_or_else(|_| key.to_owned());
            (
                core.update_available().cloned(),
                t("notificationsframe.new_version_available"),
                t("notificationsframe.changelog_button"),
            )
        };
        let Some(update) = update else {
            self.notifications = false;
            return;
        };
        let closed = show_window(ctx, "notifications", &i18n_title, [330.0, 190.0], style, |ui| {
            notification_content(ui, &update, &changelog);
        });
        self.notifications = !closed;
    }

    fn show_theme_editor(&mut self, ctx: &Context, style: &WindowStyle, icons: &Icons) {
        let Some(editor) = &mut self.theme_editor else { return };
        let uid = editor.uid();
        let mut outcome = EditorOutcome::None;
        let closed = {
            let core = lock(&self.core);
            let title = theme_editor::title(core.i18n());
            let env = EditorEnv { i18n: core.i18n(), standard_themes: core.themes().standard_themes(), icons };
            let mut clipboard = SystemClipboard;
            show_window(ctx, "theme-editor", &title, THEME_EDITOR_SIZE, style, |ui| {
                outcome = editor.show(ui, &env, &mut clipboard);
            })
        };
        let mut close = matches!(outcome, EditorOutcome::Close | EditorOutcome::SavedAndClose);
        if closed {
            close = self.theme_editor.as_mut().is_some_and(ThemeEditor::close_requested) || close;
            if !close {
                ctx.send_viewport_cmd_to(viewport_id("theme-editor"), ViewportCommand::CancelClose);
            }
        }
        if matches!(outcome, EditorOutcome::Saved | EditorOutcome::SavedAndClose) {
            if let Some(editor) = &self.theme_editor {
                lock(&self.core).save_custom_theme(uid, editor.preview());
            }
        }
        if close {
            self.theme_editor = None;
        }
    }

    fn show_calibration(&mut self, ctx: &Context, style: &WindowStyle) {
        if self.calibration.is_none() {
            return;
        }
        let detection = self.detection();
        let core = self.core.clone();
        let wizard = self.calibration.as_mut().expect("checked above");
        let title = lock(&core).i18n().get(wizard.title_key(), &[]).unwrap_or_default();
        let mut outcome = WizardOutcome::Open;
        let closed = show_window(ctx, "calibration", &title, CALIBRATION_SIZE, style, |ui| {
            let core = lock(&core);
            let preferences = core.model().preferences().clone();
            let env = WizardEnv { i18n: core.i18n(), theme: core.theme(), preferences: &preferences, detection };
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| outcome = wizard.show(ui, &env));
        });
        let wake = ctx.clone();
        self.handle_calibration(outcome, closed, Box::new(move || wake.request_repaint()));
    }

    /// Carries out what the wizard asked for: start measuring, save, or close.
    pub fn handle_calibration(&mut self, outcome: WizardOutcome, closed: bool, wake: Box<dyn Fn() + Send>) {
        let Some(wizard) = &mut self.calibration else { return };
        match outcome {
            WizardOutcome::Open => {}
            WizardOutcome::StartMeasuring => {
                let open_command = lock(&self.core).game_view().open_command.key();
                let typer = (self.typer_factory)(open_command);
                let mut core = lock(&self.core);
                let preferences = core.model().preferences().clone();
                let sender = wizard.start_session(&preferences, typer, wake);
                core.start_calibration(sender);
            }
            WizardOutcome::Save(request) => {
                lock(&self.core).save_calibration(request);
                self.close_calibration();
                return;
            }
            WizardOutcome::Cancel => {
                self.close_calibration();
                return;
            }
        }
        if closed {
            self.close_calibration();
        }
    }
}

fn notification_content(ui: &mut Ui, update: &VersionUrl, changelog: &str) {
    ui.label(format!("Version {} is available. This notification can be disabled in the settings menu.", update.tag));
    ui.add_space(8.0);
    if ui.button("Download").clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(&update.url));
    }
    if ui.button(changelog).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(&update.html_url));
    }
}

struct WindowStyle<'a> {
    theme: &'a Theme,
    always_on_top: bool,
}

fn viewport_id(id: &str) -> ViewportId {
    ViewportId::from_hash_of(id)
}

fn open_log_folder() {
    let Some(dir) = oxeye_platform::logfile::log_path().and_then(|path| path.parent().map(Path::to_path_buf)) else {
        return;
    };
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(program).arg(&dir).spawn() {
        log::warn!("Could not open {}: {e}", dir.display());
    }
}

/// Shows `content` in its own viewport; returns whether the user asked to close it.
fn show_window(
    ctx: &Context,
    id: &str,
    title: &str,
    size: [f32; 2],
    style: &WindowStyle,
    mut content: impl FnMut(&mut Ui),
) -> bool {
    let min_size = [size[0].min(560.0), size[1].min(360.0)];
    let mut builder = ViewportBuilder::default().with_title(title).with_inner_size(size).with_min_inner_size(min_size);
    static ICON: OnceLock<Option<Arc<egui::IconData>>> = OnceLock::new();
    if let Some(icon) = ICON.get_or_init(|| assets::window_icon().map(Arc::new)) {
        builder = builder.with_icon(icon.clone());
    }
    if style.always_on_top {
        builder = builder.with_always_on_top();
    }
    let mut closed = false;
    ctx.show_viewport_immediate(viewport_id(id), builder, |ui, class| {
        apply_theme(ui.style_mut(), style.theme);
        // Without multi-viewport support egui embeds the window and has already wrapped us in an egui::Window.
        if class == ViewportClass::EmbeddedWindow {
            content(ui);
        } else {
            egui::Frame::central_panel(ui.style()).show(ui, |ui| {
                // Fills the window; what the content leaves free would show the bare background.
                ui.set_min_size(ui.available_size());
                content(ui);
            });
        }
        closed = ui.ctx().input(|i| i.viewport().close_requested());
    });
    closed
}
