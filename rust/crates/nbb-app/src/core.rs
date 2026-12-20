//! Everything behind the window: the model, the services that follow it and the handlers that turn inputs into model
//! changes. It is shared as `Arc<Mutex<Core>>`, so the clipboard, hotkey and instance threads change the model
//! without waiting for a frame, like Java's listener threads do.

use std::time::{Duration, Instant};

use nbb_core::model::input::{on_clipboard_input, ActiveInstanceInputHandler, HotkeyInputHandler};
use nbb_core::model::input_data::MinecraftWorld;
use nbb_core::model::ModelState;
use nbb_core::preferences::Preferences;
use nbb_input::{model_hotkey, ClipboardInput, HotkeyAction};
use nbb_platform::mcinstance::{InstanceEvent, WorldFile};
use nbb_platform::prefs::PrefsStore;
use nbb_platform::savestate::SaveStateFile;
use nbb_services::i18n::{I18n, Language};
use nbb_services::overlay::{OverlayController, OverlaySettings, PngFileWriter, Renderer};
use nbb_services::theme::{Theme, ThemeRegistry};
use nbb_services::update_checker::VersionUrl;

use crate::input::InputHandles;
use crate::publish::StatePublisher;
use crate::save_state::{RestoreAction, SavedState};
use crate::view::{build_view, MainView, ViewContext};

const AUTO_RESET_DELAY: Duration = Duration::from_secs(15 * 60);

/// What the caller has to do after an input that only the window can carry out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRequest {
    ToggleMinimized,
}

pub struct Core {
    model: ModelState,
    i18n: I18n,
    themes: ThemeRegistry,
    instance_handler: ActiveInstanceInputHandler,
    overlay: OverlayController<PngFileWriter>,
    publishers: Vec<Box<dyn StatePublisher>>,
    store: Option<PrefsStore>,
    save_file: SaveStateFile,
    wake: Box<dyn Fn() + Send>,
    start: Instant,
    last_revision: u64,
    last_change: Instant,
    update: Option<VersionUrl>,
    window_position: Option<(i32, i32)>,
    input: Option<InputHandles>,
}

/// `Locale.getDefault()` as a tag, from the environment.
fn system_language_tag() -> String {
    let raw = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok()).unwrap_or_default();
    raw.split('.').next().unwrap_or_default().replace('_', "-")
}

pub fn world_from_file(file: &WorldFile) -> Option<MinecraftWorld> {
    Some(MinecraftWorld {
        instance_name: file.instance.minecraft_dir.display().to_string(),
        name: file.name.clone()?,
        mc_version: file.instance.mc_version,
        has_entered_end: file.has_entered_end,
    })
}

impl Core {
    pub fn new(
        mut preferences: Preferences,
        store: Option<PrefsStore>,
        save_file: SaveStateFile,
        wake: Box<dyn Fn() + Send>,
    ) -> Self {
        let stored = (!preferences.language.is_empty()).then_some(preferences.language.as_str());
        let (language, write_back) = Language::resolve(stored, &system_language_tag());
        if write_back {
            preferences.language = language.tag.to_owned();
        }
        let i18n = I18n::new(language);
        let themes = ThemeRegistry::load(&preferences.custom_themes_names, &preferences.custom_themes_string);
        let restore = preferences.save_state;
        let model = ModelState::new(preferences);
        let start = Instant::now();
        let overlay = OverlayController::new(
            PngFileWriter::new(),
            Renderer::new(i18n.clone()),
            overlay_settings(model.preferences()),
            0,
            &mut || overlay_view(&model, &i18n, &themes),
        );
        let mut core = Self {
            last_revision: model.revision(),
            model,
            i18n,
            themes,
            instance_handler: ActiveInstanceInputHandler::new(None),
            overlay,
            publishers: Vec::new(),
            store,
            save_file,
            wake,
            start,
            last_change: start,
            update: None,
            window_position: None,
            input: None,
        };
        if restore {
            core.restore_saved_state();
        }
        core
    }

    fn restore_saved_state(&mut self) {
        match self.save_file.load::<SavedState>() {
            Ok(Some(saved)) => {
                self.model.execute_immediately(&[&RestoreAction(saved)]);
                self.model.delete_history();
                self.after_change();
            }
            Ok(None) => {}
            Err(e) => eprintln!("Could not restore the saved state: {e}"),
        }
    }

    pub fn model(&self) -> &ModelState {
        &self.model
    }

    pub fn i18n(&self) -> &I18n {
        &self.i18n
    }

    pub fn theme(&self) -> &Theme {
        self.themes.get(self.model.preferences().theme)
    }

    pub fn themes(&self) -> &ThemeRegistry {
        &self.themes
    }

    pub fn view(&self) -> MainView {
        build_view(&self.model, &ViewContext { i18n: &self.i18n, theme: self.theme() })
    }

    pub fn update_available(&self) -> Option<&VersionUrl> {
        self.update.as_ref()
    }

    pub fn set_update_available(&mut self, update: VersionUrl) {
        self.update = Some(update);
        (self.wake)();
    }

    pub fn add_publisher(&mut self, mut publisher: Box<dyn StatePublisher>) {
        publisher.preferences_changed(self.model.preferences());
        publisher.publish(&self.model);
        self.publishers.push(publisher);
    }

    pub fn set_input(&mut self, input: InputHandles) {
        input.apply_preferences(self.model.preferences());
        self.input = Some(input);
    }

    /// Called after every mutation: wakes the UI and updates what follows the model.
    fn after_change(&mut self) {
        let revision = self.model.revision();
        if revision != self.last_revision {
            self.last_revision = revision;
            self.last_change = Instant::now();
            let now = self.now_ms();
            let (model, i18n, themes) = (&self.model, &self.i18n, &self.themes);
            self.overlay.mark_changed(now, &mut || overlay_view(model, i18n, themes));
            for publisher in &mut self.publishers {
                publisher.publish(&self.model);
            }
        }
        (self.wake)();
    }

    fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    // ---- inputs ----

    pub fn on_clipboard(&mut self, input: ClipboardInput) {
        on_clipboard_input(&mut self.model, input.into());
        self.after_change();
    }

    pub fn on_hotkey(&mut self, action: HotkeyAction) -> Option<WindowRequest> {
        let Some(hotkey) = model_hotkey(action) else { return Some(WindowRequest::ToggleMinimized) };
        HotkeyInputHandler::on_hotkey(&mut self.model, hotkey);
        self.after_change();
        None
    }

    pub fn on_instance_event(&mut self, event: InstanceEvent) {
        match event {
            InstanceEvent::ActiveInstanceChanged(instance) => {
                self.model.set_active_instance_mc_version(instance.mc_version);
            }
            InstanceEvent::ActiveWorldChanged(file) => {
                self.instance_handler.on_new_active_world(&mut self.model, world_from_file(&file));
            }
            InstanceEvent::ActiveWorldModified(file) => {
                let world = world_from_file(&file);
                self.instance_handler.on_active_minecraft_world_modified(&mut self.model, world.as_ref());
            }
        }
        self.after_change();
    }

    pub fn on_button(&mut self, press: impl FnOnce(&mut ModelState)) {
        press(&mut self.model);
        self.after_change();
    }

    /// Entry point for the options window: applies new preferences with all their consequences and saves them.
    pub fn update_preferences(&mut self, preferences: Preferences) {
        self.model.update_preferences(preferences);
        let prefs = self.model.preferences().clone();
        let now = self.now_ms();
        let (model, i18n, themes) = (&self.model, &self.i18n, &self.themes);
        self.overlay.set_settings(overlay_settings(&prefs), now, &mut || overlay_view(model, i18n, themes));
        if let Some(input) = &self.input {
            input.apply_preferences(&prefs);
        }
        for publisher in &mut self.publishers {
            publisher.preferences_changed(&prefs);
        }
        self.save_preferences();
        self.after_change();
    }

    /// Remembers where the window is; it is written with the preferences, not through the model.
    pub fn set_window_position(&mut self, x: i32, y: i32) {
        self.window_position = Some((x, y));
    }

    pub fn save_preferences(&self) {
        let mut preferences = self.model.preferences().clone();
        if let Some((x, y)) = self.window_position {
            preferences.window_x = x;
            preferences.window_y = y;
        }
        if let Some(store) = &self.store {
            if let Err(e) = store.save(&preferences) {
                eprintln!("Could not save preferences: {e}");
            }
        }
    }

    /// Fires due timers: the overlay's throttled redraws and the auto reset.
    pub fn tick(&mut self) {
        let now = self.now_ms();
        let (model, i18n, themes) = (&self.model, &self.i18n, &self.themes);
        self.overlay.tick(now, &mut || overlay_view(model, i18n, themes));
        if self.model.preferences().auto_reset && self.last_change.elapsed() >= AUTO_RESET_DELAY {
            self.last_change = Instant::now();
            if !self.model.locked() {
                self.model.reset();
                self.after_change();
            }
        }
    }

    /// Persists everything that outlives the process and stops the services.
    pub fn shutdown(&mut self) {
        self.save_preferences();
        if self.model.preferences().save_state {
            let saved = SavedState::capture(self.model.fundamental_state());
            if let Err(e) = self.save_file.save(&saved) {
                eprintln!("Could not save the state: {e}");
            }
        }
        for publisher in &mut self.publishers {
            publisher.shutdown();
        }
        let now = self.now_ms();
        let (model, i18n, themes) = (&self.model, &self.i18n, &self.themes);
        self.overlay.tick(now, &mut || overlay_view(model, i18n, themes));
        self.input = None;
    }
}

fn overlay_settings(preferences: &Preferences) -> OverlaySettings {
    OverlaySettings {
        enabled: preferences.use_overlay,
        auto_hide: preferences.overlay_auto_hide,
        hide_delay_secs: preferences.overlay_hide_delay,
        hide_when_locked: preferences.overlay_hide_when_locked,
        min_update_delay_ms: 100,
    }
}

fn overlay_view(model: &ModelState, i18n: &I18n, themes: &ThemeRegistry) -> nbb_services::overlay::OverlayView {
    let theme = themes.get(model.preferences().theme);
    build_view(model, &ViewContext { i18n, theme }).overlay
}

#[cfg(test)]
mod tests {
    use nbb_input::parse_clipboard;

    use super::*;

    const THROWS: [&str; 2] = [
        "/execute in minecraft:overworld run tp @s 1477.68 70.00 -211.29 -103.76 -31.31",
        "/execute in minecraft:overworld run tp @s 1478.10 70.00 -209.18 -103.92 -31.64",
    ];

    fn core(dir: &std::path::Path) -> Core {
        Core::new(Preferences::default(), None, SaveStateFile::at(dir.join("state.json")), Box::new(|| {}))
    }

    #[test]
    fn clipboard_and_hotkeys_change_the_model() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        for throw in THROWS {
            core.on_clipboard(parse_clipboard(throw).unwrap());
        }
        assert_eq!(core.model().throws().len(), 2);
        assert!(core.on_hotkey(HotkeyAction::Lock).is_none());
        assert!(core.model().locked());
        assert_eq!(core.on_hotkey(HotkeyAction::Minimize), Some(WindowRequest::ToggleMinimized));
    }

    #[test]
    fn the_state_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = core(dir.path());
        for throw in THROWS {
            first.on_clipboard(parse_clipboard(throw).unwrap());
        }
        first.on_hotkey(HotkeyAction::Lock);
        let weight = first.model().top_prediction().unwrap().chunk.weight;
        first.shutdown();

        let second = core(dir.path());
        assert_eq!(second.model().throws().len(), 2);
        assert!(second.model().locked());
        // JSON without `float_roundtrip` can be off in the last digit.
        assert!((second.model().top_prediction().unwrap().chunk.weight - weight).abs() < 1e-9);
        assert!(!second.model().can_undo());
    }

    #[test]
    fn publishers_see_every_change() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        struct Counter(Arc<AtomicUsize>);
        impl StatePublisher for Counter {
            fn publish(&mut self, _: &ModelState) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        let count = Arc::new(AtomicUsize::new(0));
        core.add_publisher(Box::new(Counter(count.clone())));
        let before = count.load(Ordering::SeqCst);
        core.on_clipboard(parse_clipboard(THROWS[0]).unwrap());
        assert!(count.load(Ordering::SeqCst) > before);
    }
}
