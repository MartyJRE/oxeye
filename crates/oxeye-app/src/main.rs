// Release builds are GUI apps on Windows; without this, Windows opens a console window next to oxeye.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};

use eframe::egui::{self, Vec2, ViewportBuilder};
use oxeye_app::api::ApiPublisher;
use oxeye_app::app::NinjabrainApp;
use oxeye_app::assets::{self, Icons};
use oxeye_app::core::Core;
use oxeye_app::input::{self, lock, WindowRequests};
use oxeye_app::prefs_load;
use oxeye_platform::prefs::PrefsStore;
use oxeye_platform::savestate::SaveStateFile;
use oxeye_services::overlay::Renderer;

fn window_icon() -> Option<egui::IconData> {
    let image = image::load_from_memory(assets::APP_ICON).ok()?.to_rgba8();
    Some(egui::IconData { width: image.width(), height: image.height(), rgba: image.into_raw() })
}

fn main() -> eframe::Result {
    oxeye_platform::logfile::init(oxeye_app::view::VERSION);
    let store = PrefsStore::in_config_dir();
    let preferences = prefs_load::load_preferences(store.as_ref());
    let ctx = egui::Context::default();
    let wake = {
        let ctx = ctx.clone();
        move || ctx.request_repaint()
    };

    let core = Core::new(preferences.clone(), store, SaveStateFile::in_temp_dir(), Box::new(wake.clone()));
    let initial_size = {
        let overlay = core.view().overlay;
        let (width, height) = Renderer::new(core.i18n().clone()).image_size(&overlay);
        Vec2::new(width as f32, height as f32)
    };
    let core = Arc::new(Mutex::new(core));
    let requests = Arc::new(WindowRequests::default());

    let mut viewport = ViewportBuilder::default()
        .with_title("oxeye")
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_inner_size(initial_size)
        .with_position(egui::pos2(preferences.window_x as f32, preferences.window_y as f32));
    if preferences.always_on_top {
        viewport = viewport.with_always_on_top();
    }
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        #[cfg(windows)]
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native_ext(
        "oxeye",
        options,
        Some(ctx),
        Box::new(move |cc| {
            assets::install_fonts(&cc.egui_ctx, lock(&core).i18n().language().tag);
            let icons = Icons::load(&cc.egui_ctx);
            let handles = input::start(&core, &preferences, &requests, wake);
            lock(&core).set_input(handles);
            let handler = lock(&core).api_command_handler();
            lock(&core).add_publisher(Box::new(ApiPublisher::with_control(oxeye_app::view::VERSION, handler)));
            Ok(Box::new(NinjabrainApp::new(core, icons, requests, initial_size)))
        }),
    )
}
