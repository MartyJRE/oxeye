//! Child windows must draw their contents when egui embeds them because the backend has no multi-viewport support.

use std::sync::{Arc, Mutex};

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use oxeye_app::assets::Icons;
use oxeye_app::core::Core;
use oxeye_app::windows::ChildWindows;
use oxeye_core::preferences::Preferences;
use oxeye_platform::savestate::SaveStateFile;

#[test]
fn embedded_settings_window_shows_its_contents() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(Preferences::default(), None, SaveStateFile::at(dir.path().join("s.json")), Box::new(|| {}));
    let mut windows = ChildWindows::new(Arc::new(Mutex::new(core)));
    windows.open_settings();
    let mut icons: Option<Icons> = None;
    let mut harness = Harness::builder().with_size(egui::vec2(900.0, 900.0)).build_ui(|ui| {
        let icons = icons.get_or_insert_with(|| Icons::load(ui.ctx()));
        windows.show(ui.ctx(), icons);
    });
    harness.run();
    assert!(harness.ctx.embed_viewports(), "the headless harness should exercise the embedded path");
    for label in ["Basic", "Advanced"] {
        assert!(harness.query_all_by_label(label).count() > 0, "settings window shows no {label:?} text");
    }
}
