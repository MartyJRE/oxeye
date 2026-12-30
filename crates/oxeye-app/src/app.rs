use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Vec2, ViewportCommand, WindowLevel};
use oxeye_core::health::{beat, Beat};
use oxeye_core::model::input::ButtonInputHandler;
use oxeye_services::update_checker::GithubUpdateChecker;

use crate::assets::{self, Icons};
use crate::input::{lock, SharedCore, WindowRequests};
use crate::ui::{draw_main_window, FrameParams, UiAction};
use crate::windows::ChildWindows;

const TRANSLUCENT_OPACITY: f32 = 0.75;
const POSITION_SAVE_DELAY: Duration = Duration::from_secs(1);

pub struct NinjabrainApp {
    core: SharedCore,
    icons: Icons,
    requests: Arc<WindowRequests>,
    children: ChildWindows,
    started: Instant,
    last_size: Vec2,
    minimized: bool,
    always_on_top: bool,
    position: Option<(i32, i32)>,
    moved_at: Option<Instant>,
    checked_on_screen: bool,
    update_check_started: bool,
    language_revision: u64,
}

impl NinjabrainApp {
    pub fn new(core: SharedCore, icons: Icons, requests: Arc<WindowRequests>, initial_size: Vec2) -> Self {
        let always_on_top = lock(&core).model().preferences().always_on_top;
        Self {
            children: ChildWindows::new(core.clone()),
            core,
            icons,
            requests,
            started: Instant::now(),
            last_size: initial_size,
            minimized: false,
            always_on_top,
            position: None,
            moved_at: None,
            checked_on_screen: false,
            update_check_started: false,
            language_revision: 0,
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: UiAction) {
        match action {
            UiAction::Undo => lock(&self.core).on_button(ButtonInputHandler::on_undo_button_pressed),
            UiAction::Redo => lock(&self.core).on_button(ButtonInputHandler::on_redo_button_pressed),
            UiAction::Reset => lock(&self.core).on_button(ButtonInputHandler::on_reset_button_pressed),
            UiAction::RemoveThrow(i) => {
                lock(&self.core).on_button(|m| ButtonInputHandler::on_remove_throw_button_pressed(m, i));
            }
            UiAction::ToggleIgnoreThrow(i) => {
                lock(&self.core).on_button(|m| ButtonInputHandler::on_toggle_ignore_throw_button_pressed(m, i));
            }
            UiAction::ToggleTrustThrow(i) => {
                lock(&self.core).on_button(|m| ButtonInputHandler::on_toggle_trust_throw_button_pressed(m, i));
            }
            UiAction::RemoveFossil => lock(&self.core).on_button(ButtonInputHandler::on_remove_fossil_button_pressed),
            UiAction::RemoveStructure(s) => {
                lock(&self.core)
                    .on_button(|m| ButtonInputHandler::on_remove_all_advancements_structure_button_pressed(m, s));
            }
            UiAction::OpenSettings => self.children.open_settings(),
            UiAction::OpenNotifications => self.children.open_notifications(),
            UiAction::OpenAbout => self.children.open_about(),
            UiAction::Minimize => {
                self.minimized = true;
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
            UiAction::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
        }
    }

    /// Like Java's notifications button: checks once, and again when the setting is switched on later.
    fn start_update_check(&mut self) {
        if self.update_check_started || !lock(&self.core).model().preferences().check_for_updates {
            return;
        }
        self.update_check_started = true;
        let target = self.core.clone();
        GithubUpdateChecker::new(crate::view::VERSION).check(move |update| lock(&target).set_update_available(update));
    }

    fn reload_fonts_on_language_change(&mut self, ctx: &egui::Context) {
        let core = lock(&self.core);
        if core.language_revision() != self.language_revision {
            self.language_revision = core.language_revision();
            assets::install_fonts(ctx, core.i18n().language().tag);
        }
    }

    /// One frame of the main window and every window opened from it.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        beat(Beat::UiFrame);
        let ctx = ui.ctx().clone();
        self.minimized = false;
        self.track_window(&ctx);

        self.start_update_check();
        self.reload_fonts_on_language_change(&ctx);
        let display_height =
            ctx.input(|i| i.viewport().monitor_size.map(|size| f64::from(size.y * i.pixels_per_point)));
        lock(&self.core).set_display_height(display_height);
        let (output, translucent, always_on_top, update) = {
            let core = lock(&self.core);
            let preferences = core.model().preferences();
            let view = core.view();
            let update = core.update_available().cloned();
            let params = FrameParams {
                view: &view,
                i18n: core.i18n(),
                icons: &self.icons,
                update_available: update.is_some(),
                opacity: if preferences.translucent { TRANSLUCENT_OPACITY } else { 1.0 },
                time_secs: self.started.elapsed().as_secs_f64(),
                interactive: true,
            };
            let output = draw_main_window(ui, &params);
            (output, preferences.translucent, preferences.always_on_top, update)
        };
        let _ = translucent;

        if output.size != self.last_size {
            self.last_size = output.size;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(output.size));
        }
        if always_on_top != self.always_on_top {
            self.always_on_top = always_on_top;
            let level = if always_on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
        }
        for action in output.actions {
            self.apply(&ctx, action);
        }
        self.children.show(&ctx, &self.icons);
        if update.is_some() {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }

    pub fn children(&mut self) -> &mut ChildWindows {
        &mut self.children
    }

    fn track_window(&mut self, ctx: &egui::Context) {
        let (outer, monitor) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
        let Some(outer) = outer else { return };
        if !self.checked_on_screen {
            self.checked_on_screen = true;
            if let Some(monitor) = monitor {
                let on_screen =
                    outer.min.x >= 0.0 && outer.min.y >= 0.0 && outer.max.x <= monitor.x && outer.max.y <= monitor.y;
                if !on_screen {
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(100.0, 100.0)));
                }
            }
        }
        let position = (outer.min.x.round() as i32, outer.min.y.round() as i32);
        if self.position != Some(position) {
            if self.position.is_some() {
                self.moved_at = Some(Instant::now());
            }
            self.position = Some(position);
            lock(&self.core).set_window_position(position.0, position.1);
        }
        if let Some(moved_at) = self.moved_at {
            if moved_at.elapsed() >= POSITION_SAVE_DELAY {
                self.moved_at = None;
                lock(&self.core).save_preferences();
            } else {
                ctx.request_repaint_after(POSITION_SAVE_DELAY);
            }
        }
    }
}

impl eframe::App for NinjabrainApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.requests.take_toggle_minimized() {
            self.minimized = !self.minimized;
            ctx.send_viewport_cmd(ViewportCommand::Minimized(self.minimized));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        lock(&self.core).shutdown();
    }
}
