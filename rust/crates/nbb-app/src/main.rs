use std::sync::{Arc, Mutex};

use eframe::egui::{self, Vec2, ViewportBuilder};
use nbb_app::app::NinjabrainApp;
use nbb_app::assets::{self, Icons};
use nbb_app::core::Core;
use nbb_app::input::{self, lock, WindowRequests};
use nbb_core::preferences::Preferences;
use nbb_platform::prefs::PrefsStore;
use nbb_platform::savestate::SaveStateFile;
use nbb_services::overlay::Renderer;
use nbb_services::update_checker::GithubUpdateChecker;

fn load_preferences(store: Option<&PrefsStore>) -> Preferences {
    let Some(store) = store else { return Preferences::default() };
    store.load_or_import_java::<Preferences>().unwrap_or_else(|e| {
        eprintln!("Could not load preferences, using defaults: {e}");
        Preferences::default()
    })
}

fn window_icon() -> Option<egui::IconData> {
    let image = image::load_from_memory(assets::APP_ICON).ok()?.to_rgba8();
    Some(egui::IconData { width: image.width(), height: image.height(), rgba: image.into_raw() })
}

fn main() -> eframe::Result {
    let store = PrefsStore::in_config_dir();
    let preferences = load_preferences(store.as_ref());
    let ctx = egui::Context::default();
    let wake = {
        let ctx = ctx.clone();
        move || ctx.request_repaint()
    };

    let core = Core::new(preferences.clone(), store, SaveStateFile::in_temp_dir(), Box::new(wake.clone()));
    let check_for_updates = preferences.check_for_updates;
    let initial_size = {
        let overlay = core.view().overlay;
        let (width, height) = Renderer::new(core.i18n().clone()).frame_size(&overlay);
        Vec2::new(width as f32, height as f32)
    };
    let core = Arc::new(Mutex::new(core));
    let requests = Arc::new(WindowRequests::default());

    let mut viewport = ViewportBuilder::default()
        .with_title("Ninjabrain Bot")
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
    let options = eframe::NativeOptions { viewport, ..Default::default() };

    eframe::run_native_ext(
        "Ninjabrain Bot",
        options,
        Some(ctx),
        Box::new(move |cc| {
            assets::install_fonts(&cc.egui_ctx, &lock(&core).i18n().language().tag);
            let icons = Icons::load(&cc.egui_ctx);
            let handles = input::start(&core, &preferences, &requests, wake);
            lock(&core).set_input(handles);
            if check_for_updates {
                let target = core.clone();
                let checker = GithubUpdateChecker::new(nbb_app::view::VERSION);
                checker.check(move |update| lock(&target).set_update_available(update));
            }
            // The HTTP API publisher is registered here: `lock(&core).add_publisher(Box::new(...))`.
            Ok(Box::new(NinjabrainApp::new(core, icons, requests, initial_size)))
        }),
    )
}
