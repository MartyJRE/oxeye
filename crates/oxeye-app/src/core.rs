//! Everything behind the window: the model, the services that follow it and the handlers that turn inputs into model
//! changes. It is shared as `Arc<Mutex<Core>>`, so the clipboard, hotkey and instance threads change the model
//! without waiting for a frame, like Java's listener threads do.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use oxeye_core::endereye::DetectedGameView;
use oxeye_core::model::input::{on_clipboard_input, ActiveInstanceInputHandler, HotkeyInputHandler};
use oxeye_core::model::input_data::MinecraftWorld;
use oxeye_core::model::ModelState;
use oxeye_core::preferences::Preferences;
use oxeye_input::{
    hotkey_action, model_hotkey, parse_clipboard_with, ClipboardInput, HotkeyAction, KeyboardListener, WorldNames,
};
use oxeye_platform::logfile;
use oxeye_platform::mcinstance::{InstanceEvent, WorldFile};
use oxeye_platform::prefs::PrefsStore;
use oxeye_platform::savestate::SaveStateFile;
use oxeye_services::api::{ApiCommand, CommandHandler};
use oxeye_services::i18n::{I18n, Language};
use oxeye_services::overlay::{OverlayController, OverlaySettings, PngFileWriter, Renderer};
use oxeye_services::theme::{CustomTheme, Theme, ThemeRegistry, DARK_THEME_UID};
use oxeye_services::update_checker::VersionUrl;

use crate::calibration::history::{CalibrationHistory, HISTORY_FILE_NAME};
use crate::calibration::SaveRequest;
use crate::input::{GameViewReading, InputHandles};
use crate::publish::StatePublisher;
use crate::save_state::{RestoreAction, SavedState};
use crate::view::{build_view, MainView, ViewContext};

fn auto_reset_delay(preferences: &Preferences) -> Duration {
    Duration::from_secs(60 * u64::from(preferences.auto_reset_minutes.clamp(1, 120).unsigned_abs()))
}

/// What the caller has to do after an input that only the window can carry out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRequest {
    ToggleMinimized,
}

/// What the calibration dialog is fed with while it is open, with the preferences in effect at that moment.
#[derive(Debug, Clone)]
pub enum CalibrationInput {
    /// With the game view read when the input arrived.
    Clipboard(ClipboardInput, Box<Preferences>, DetectedGameView),
    Increment(Box<Preferences>),
    Decrement(Box<Preferences>),
    /// From the dialog: remove a throw to measure it again.
    RemoveThrow(usize, Box<Preferences>),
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
    keyboard: Option<Arc<Mutex<KeyboardListener>>>,
    hotkeys_available: bool,
    supports_world_reading: bool,
    calibration: Option<Sender<CalibrationInput>>,
    language_revision: u64,
    game_view: GameViewReading,
    calibration_history: CalibrationHistory,
    api_commands: Option<Receiver<ApiCommand>>,
    input_status: InputStatus,
}

/// What reached the core so far, shown in the settings to tell why nothing happens.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputStatus {
    /// When the last position was read from the clipboard, and what became of it.
    pub last_clipboard: Option<(Instant, ClipboardOutcome)>,
    pub instance: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardOutcome {
    ThrowAdded,
    NoThrow,
    Locked,
}

/// `Locale.getDefault()` as a tag, from the environment.
fn system_language_tag() -> String {
    let raw = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok()).unwrap_or_default();
    raw.split('.').next().unwrap_or_default().replace('_', "-")
}

/// A world whose name is not known yet is still a world, as Java's nameless `MinecraftWorldFile` is.
pub fn world_from_file(file: &WorldFile) -> MinecraftWorld {
    MinecraftWorld {
        instance_name: file.instance.minecraft_dir.display().to_string(),
        name: file.name.clone().unwrap_or_default(),
        mc_version: file.instance.mc_version,
        has_entered_end: file.has_entered_end,
    }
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
        logfile::set_debug(preferences.debug_mode);
        let history_file = store.as_ref().and_then(|s| s.path().parent()).map(|dir| dir.join(HISTORY_FILE_NAME));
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
            keyboard: None,
            hotkeys_available: false,
            supports_world_reading: false,
            calibration: None,
            language_revision: 0,
            game_view: GameViewReading::default(),
            calibration_history: CalibrationHistory::load(history_file),
            api_commands: None,
            input_status: InputStatus::default(),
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
            Err(e) => log::warn!("Could not restore the saved state: {e}"),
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

    /// A newer release, unless update notifications are switched off.
    pub fn update_available(&self) -> Option<&VersionUrl> {
        self.update.as_ref().filter(|_| self.model.preferences().check_for_updates)
    }

    pub fn set_update_available(&mut self, update: VersionUrl) {
        self.update = Some(update);
        (self.wake)();
    }

    pub fn add_publisher(&mut self, mut publisher: Box<dyn StatePublisher>) {
        publisher.preferences_changed(self.model.effective_preferences());
        publisher.publish(&self.model);
        self.publishers.push(publisher);
    }

    pub fn set_input(&mut self, input: InputHandles) {
        input.apply_preferences(self.model.effective_preferences());
        self.keyboard = Some(input.listener());
        self.hotkeys_available = input.hotkeys_available();
        self.supports_world_reading = input.supports_world_reading();
        self.input = Some(input);
    }

    /// Where the settings window captures hotkeys. Without it the hotkey settings are hidden, like Java's
    /// `KeyboardListener.registered`.
    pub fn set_keyboard(&mut self, listener: Arc<Mutex<KeyboardListener>>) {
        self.keyboard = Some(listener);
        self.hotkeys_available = true;
    }

    pub fn keyboard(&self) -> Option<Arc<Mutex<KeyboardListener>>> {
        self.keyboard.clone().filter(|_| self.hotkeys_available())
    }

    pub fn hotkeys_available(&self) -> bool {
        self.hotkeys_available && self.input.as_ref().is_none_or(InputHandles::hotkeys_available)
    }

    pub fn supports_world_reading(&self) -> bool {
        self.supports_world_reading
    }

    /// Bumped when the language changes, so the window can reload its fonts.
    pub fn language_revision(&self) -> u64 {
        self.language_revision
    }

    /// What the publishers want the user to see, such as the API port being taken.
    pub fn publisher_errors(&self) -> Vec<String> {
        self.publishers.iter().filter_map(|p| p.error(&self.i18n)).collect()
    }

    /// Redirects clipboard input and the angle hotkeys to the calibration dialog and freezes the model, like
    /// Java disabling its action executor.
    pub fn start_calibration(&mut self, sink: Sender<CalibrationInput>) {
        if self.calibration.is_none() {
            self.model.disable_actions();
        }
        self.calibration = Some(sink);
    }

    pub fn stop_calibration(&mut self) {
        if self.calibration.take().is_some() {
            self.model.enable_actions();
        }
    }

    pub fn is_calibrating(&self) -> bool {
        self.calibration.is_some()
    }

    pub fn calibration_history(&self) -> &CalibrationHistory {
        &self.calibration_history
    }

    /// Applies a finished calibration: the σ, the crosshair correction if it was adjusted, and the history entry.
    pub fn save_calibration(&mut self, request: SaveRequest) {
        let mut preferences = self.model.preferences().clone();
        let mut record = request.record;
        record.previous_sigma = Some(request.target.get(&preferences));
        record.previous_crosshair_correction = request.crosshair_correction.map(|_| preferences.crosshair_correction);
        request.target.set(&mut preferences, request.sigma);
        if let Some(correction) = request.crosshair_correction {
            preferences.crosshair_correction = correction;
        }
        self.update_preferences(preferences);
        self.calibration_history.push(record);
    }

    /// Goes back to the σ, and the crosshair correction if that calibration changed it, from before the history
    /// entry at `index`. Returns whether the entry could be restored (older files do not record the previous values).
    pub fn restore_calibration(&mut self, index: usize) -> bool {
        let Some(record) = self.calibration_history.records().get(index).cloned() else { return false };
        let (Some(target), Some(sigma)) = (record.target(), record.previous_sigma) else { return false };
        let mut preferences = self.model.preferences().clone();
        target.set(&mut preferences, sigma);
        if let Some(correction) = record.previous_crosshair_correction {
            preferences.crosshair_correction = correction;
        }
        self.update_preferences(preferences);
        true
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
        if let Some(sink) = &self.calibration {
            let preferences = Box::new(self.model.effective_preferences().clone());
            log::info!("Position read from the clipboard: it went to the open calibration");
            let _ = sink.send(CalibrationInput::Clipboard(input, preferences, self.game_view.view));
            return;
        }
        let throws_before = self.model.throws().to_vec();
        let consumer = self.what_takes_positions();
        on_clipboard_input(&mut self.model, input.into());
        let outcome = if self.model.locked() {
            ClipboardOutcome::Locked
        } else if self.model.throws() != throws_before.as_slice() {
            ClipboardOutcome::ThrowAdded
        } else {
            ClipboardOutcome::NoThrow
        };
        let count = self.model.throws().len();
        if outcome == ClipboardOutcome::ThrowAdded {
            log::info!("Position read from the clipboard: throw added, {count} now");
        } else {
            let reason =
                consumer.unwrap_or("not measured in the Overworld, looking down, or a repeat of the last throw");
            log::info!("Position read from the clipboard: no throw added, {count} still ({reason})");
        }
        self.input_status.last_clipboard = Some((Instant::now(), outcome));
        self.after_change();
    }

    /// What F3+C feeds instead of the throw list, if anything.
    pub fn what_takes_positions(&self) -> Option<&'static str> {
        let boat = self.model.boat_data_state();
        if self.is_calibrating() {
            Some("the calibration is open")
        } else if self.model.locked() {
            Some("the calculator is locked")
        } else if self.model.all_advancements_mode_enabled() {
            Some("all advancements mode is on")
        } else if self.model.effective_preferences().use_precise_angle && boat.entering_boat() {
            Some("waiting for the angle of the boat")
        } else if self.model.effective_preferences().use_precise_angle && boat.reducing_modulo_360() {
            Some("waiting for the boat angle modulo 360")
        } else {
            None
        }
    }

    pub fn input_status(&self) -> &InputStatus {
        &self.input_status
    }

    /// The latest game window reading; new detailed throws record it. Verified-run mode keeps none.
    pub fn set_game_view(&mut self, reading: GameViewReading) {
        let reading = if self.model.verified_run_mode() { GameViewReading::default() } else { reading };
        self.game_view = reading;
        self.model.set_detected_game_view(reading.view);
    }

    /// Height in physical pixels of the display the window is on, which tells a zoomed game window apart.
    pub fn set_display_height(&mut self, height: Option<f64>) {
        self.model.set_display_height(height);
    }

    pub fn game_view(&self) -> GameViewReading {
        self.game_view
    }

    /// The handler for the HTTP API's control endpoints. It only queues the command, because it runs on a server
    /// thread that must not wait for this core; [`tick`](Self::tick) carries the commands out.
    pub fn api_command_handler(&mut self) -> CommandHandler {
        let (sender, receiver) = mpsc::channel();
        self.api_commands = Some(receiver);
        let sender = Mutex::new(sender);
        Arc::new(move |command| {
            if let Ok(sender) = sender.lock() {
                let _ = sender.send(command);
            }
        })
    }

    fn on_api_command(&mut self, command: ApiCommand) {
        // The server refuses control requests in verified-run mode; this catches ones queued just before.
        if !self.model.effective_preferences().api_allow_control {
            return;
        }
        match command {
            ApiCommand::Hotkey(hotkey) => {
                self.on_hotkey(hotkey_action(hotkey));
            }
            ApiCommand::Clipboard(text) => {
                if let Some(input) = parse_clipboard_with(&text, world_names(self.model.effective_preferences())) {
                    self.on_clipboard(input);
                }
            }
        }
    }

    pub fn on_hotkey(&mut self, action: HotkeyAction) -> Option<WindowRequest> {
        if let Some(sink) = &self.calibration {
            let preferences = Box::new(self.model.effective_preferences().clone());
            match action {
                HotkeyAction::Increment => drop(sink.send(CalibrationInput::Increment(preferences))),
                HotkeyAction::Decrement => drop(sink.send(CalibrationInput::Decrement(preferences))),
                HotkeyAction::Minimize => return Some(WindowRequest::ToggleMinimized),
                _ => {}
            }
            return None;
        }
        let Some(hotkey) = model_hotkey(action) else { return Some(WindowRequest::ToggleMinimized) };
        HotkeyInputHandler::on_hotkey(&mut self.model, hotkey);
        self.after_change();
        None
    }

    pub fn on_instance_event(&mut self, event: InstanceEvent) {
        match event {
            InstanceEvent::ActiveInstanceChanged(instance) => {
                self.model.set_active_instance_mc_version(instance.mc_version);
                self.input_status.instance = Some(instance.minecraft_dir);
            }
            InstanceEvent::ActiveWorldChanged(file) => {
                self.instance_handler.on_new_active_world(&mut self.model, Some(world_from_file(&file)));
            }
            InstanceEvent::ActiveWorldModified(file) => {
                let world = world_from_file(&file);
                self.instance_handler.on_active_minecraft_world_modified(&mut self.model, Some(&world));
            }
        }
        self.after_change();
    }

    pub fn on_button(&mut self, press: impl FnOnce(&mut ModelState)) {
        press(&mut self.model);
        self.after_change();
    }

    /// Entry point for the options window: applies new preferences with all their consequences and saves them.
    /// Verified-run mode only changes while no throws are recorded.
    pub fn update_preferences(&mut self, mut preferences: Preferences) {
        let old = self.model.preferences();
        let auto_reset_before = (old.auto_reset, old.auto_reset_minutes);
        if preferences.verified_run_mode != old.verified_run_mode && !self.model.throws().is_empty() {
            preferences.verified_run_mode = old.verified_run_mode;
        }
        self.model.update_preferences(preferences);
        if self.model.verified_run_mode() {
            self.set_game_view(GameViewReading::default());
        }
        let prefs = self.model.preferences().clone();
        let effective = self.model.effective_preferences().clone();
        logfile::set_debug(prefs.debug_mode);
        if (prefs.auto_reset, prefs.auto_reset_minutes) != auto_reset_before {
            self.last_change = Instant::now();
        }
        let now = self.now_ms();
        let (model, i18n, themes) = (&self.model, &self.i18n, &self.themes);
        self.overlay.set_settings(overlay_settings(&prefs), now, &mut || overlay_view(model, i18n, themes));
        self.overlay.mark_changed(now, &mut || overlay_view(model, i18n, themes));
        if let Some(input) = &self.input {
            input.apply_preferences(&effective);
        }
        for publisher in &mut self.publishers {
            publisher.preferences_changed(&effective);
            publisher.publish(&self.model);
        }
        self.save_preferences();
        self.last_revision = self.model.revision();
        (self.wake)();
    }

    /// Switches the UI language at once. Unknown tags are ignored.
    pub fn set_language(&mut self, tag: &str) {
        let Some(language) = Language::from_tag(tag) else { return };
        if language == self.i18n.language() {
            return;
        }
        self.i18n = I18n::new(language);
        self.overlay.set_renderer(Renderer::new(self.i18n.clone()));
        self.language_revision += 1;
        let mut preferences = self.model.preferences().clone();
        preferences.language = language.tag.to_owned();
        self.update_preferences(preferences);
    }

    pub fn create_custom_theme(&mut self) -> i32 {
        let uid = self.themes.create_custom_theme();
        self.persist_themes(None);
        uid
    }

    /// Falls back to the dark theme when the deleted one was in use.
    pub fn delete_custom_theme(&mut self, uid: i32) {
        if self.themes.delete_custom_theme(uid) {
            self.persist_themes((self.model.preferences().theme == uid).then_some(DARK_THEME_UID));
        }
    }

    /// Replaces a custom theme with the edited copy, name included.
    pub fn save_custom_theme(&mut self, uid: i32, edited: &CustomTheme) {
        if let Some(theme) = self.themes.get_custom_mut(uid) {
            theme.set_from_theme(edited.theme(), true);
            self.persist_themes(None);
        }
    }

    fn persist_themes(&mut self, select: Option<i32>) {
        let (names, strings) = self.themes.serialize_custom_themes();
        let mut preferences = self.model.preferences().clone();
        preferences.custom_themes_names = names;
        preferences.custom_themes_string = strings;
        if let Some(uid) = select {
            preferences.theme = uid;
        }
        self.update_preferences(preferences);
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
                log::warn!("Could not save preferences: {e}");
            }
        }
    }

    /// Fires due timers: the overlay's throttled redraws and the auto reset.
    pub fn tick(&mut self) {
        let commands: Vec<ApiCommand> = self.api_commands.iter().flat_map(|r| r.try_iter()).collect();
        for command in commands {
            self.on_api_command(command);
        }
        let now = self.now_ms();
        let (model, i18n, themes) = (&self.model, &self.i18n, &self.themes);
        self.overlay.tick(now, &mut || overlay_view(model, i18n, themes));
        if self.model.preferences().auto_reset
            && self.last_change.elapsed() >= auto_reset_delay(self.model.preferences())
        {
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
                log::warn!("Could not save the state: {e}");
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

/// Verified-run mode reads world names like Ninjabrain Bot 1.5.2.
pub fn world_names(effective: &Preferences) -> WorldNames {
    if effective.verified_run_mode {
        WorldNames::Ninjabrain152
    } else {
        WorldNames::Custom
    }
}

fn overlay_settings(preferences: &Preferences) -> OverlaySettings {
    OverlaySettings {
        enabled: preferences.use_overlay,
        auto_hide: preferences.overlay_auto_hide,
        hide_delay_secs: preferences.overlay_hide_delay,
        hide_when_locked: preferences.overlay_hide_when_locked,
        hide_when_idle: preferences.overlay_hide_when_idle,
        min_update_delay_ms: 100,
    }
}

fn overlay_view(model: &ModelState, i18n: &I18n, themes: &ThemeRegistry) -> oxeye_services::overlay::OverlayView {
    let theme = themes.get(model.preferences().theme);
    build_view(model, &ViewContext { i18n, theme }).overlay
}

#[cfg(test)]
mod tests {
    use oxeye_input::parse_clipboard;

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
    fn calibration_takes_over_the_inputs_until_it_stops() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        let (sink, inputs) = std::sync::mpsc::channel();
        core.start_calibration(sink);
        core.on_clipboard(parse_clipboard(THROWS[0]).unwrap());
        assert!(core.model().throws().is_empty());
        assert!(matches!(inputs.try_recv(), Ok(CalibrationInput::Clipboard(..))));
        assert!(core.on_hotkey(HotkeyAction::Increment).is_none());
        assert!(matches!(inputs.try_recv(), Ok(CalibrationInput::Increment(_))));
        assert_eq!(core.on_hotkey(HotkeyAction::Minimize), Some(WindowRequest::ToggleMinimized));
        core.on_hotkey(HotkeyAction::Lock);
        assert!(!core.model().locked());
        core.stop_calibration();
        core.on_clipboard(parse_clipboard(THROWS[0]).unwrap());
        assert_eq!(core.model().throws().len(), 1);
    }

    #[test]
    fn api_commands_are_queued_and_carried_out_on_the_next_tick() {
        use oxeye_core::model::input_data::Hotkey;
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        core.update_preferences(Preferences { api_allow_control: true, ..core.model().preferences().clone() });
        let handler = core.api_command_handler();
        handler(ApiCommand::Clipboard(THROWS[0].to_owned()));
        handler(ApiCommand::Clipboard("not a position".to_owned()));
        assert!(core.model().throws().is_empty(), "nothing happens on the server thread");
        core.tick();
        assert_eq!(core.model().throws().len(), 1);
        handler(ApiCommand::Hotkey(Hotkey::Increment));
        core.tick();
        assert_eq!(core.model().throws()[0].correction_increments, 1);
        handler(ApiCommand::Hotkey(Hotkey::Reset));
        core.tick();
        assert!(core.model().throws().is_empty());
    }

    #[test]
    fn verified_run_mode_drops_queued_api_commands_and_reads_world_names_like_1_5_2() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        let verified = Preferences { verified_run_mode: true, api_allow_control: true, ..Preferences::default() };
        core.update_preferences(verified);
        let handler = core.api_command_handler();
        handler(ApiCommand::Clipboard(THROWS[0].to_owned()));
        core.tick();
        assert!(core.model().throws().is_empty(), "control is off in verified-run mode");
        assert_eq!(world_names(core.model().effective_preferences()), WorldNames::Ninjabrain152);
    }

    #[test]
    fn verified_run_mode_only_switches_with_no_throws_and_keeps_no_game_view() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        core.on_clipboard(parse_clipboard(THROWS[0]).unwrap());
        let on = Preferences { verified_run_mode: true, ..core.model().preferences().clone() };
        core.update_preferences(on.clone());
        assert!(!core.model().verified_run_mode(), "blocked while a throw is recorded");
        core.on_button(|m| m.reset());
        let reading = GameViewReading {
            view: DetectedGameView { height: Some(16384.0), fov: Some(70.0) },
            exact: true,
            mouse_sensitivity: Some(0.5),
            ..GameViewReading::default()
        };
        core.set_game_view(reading);
        core.update_preferences(on);
        assert!(core.model().verified_run_mode());
        assert_eq!(core.game_view(), GameViewReading::default());
        core.set_game_view(reading);
        assert_eq!(core.model().detected_game_view(), DetectedGameView::default());
        core.on_clipboard(parse_clipboard(THROWS[0]).unwrap());
        let off = Preferences { verified_run_mode: false, ..core.model().preferences().clone() };
        core.update_preferences(off);
        assert!(core.model().verified_run_mode(), "and blocked again until the next reset");
    }

    #[test]
    fn a_port_that_cannot_be_bound_gives_an_actionable_message() {
        use crate::api::ApiPublisher;
        let taken = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let port = taken.local_addr().unwrap().port();
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        core.add_publisher(Box::new(ApiPublisher::new("test")));
        assert!(core.publisher_errors().is_empty());
        core.update_preferences(Preferences {
            enable_http_server: true,
            http_port: i32::from(port),
            ..core.model().preferences().clone()
        });
        let errors = core.publisher_errors();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].starts_with(&format!("Port {port} is unavailable")), "{errors:?}");
        assert!(errors[0].contains("Hyper-V") && errors[0].ends_with("Choose another port."), "{errors:?}");
    }

    #[test]
    fn the_auto_reset_delay_follows_the_preference() {
        assert_eq!(auto_reset_delay(&Preferences::default()), Duration::from_secs(15 * 60));
        let prefs = Preferences { auto_reset_minutes: 90, ..Preferences::default() };
        assert_eq!(auto_reset_delay(&prefs), Duration::from_secs(90 * 60));
        let prefs = Preferences { auto_reset_minutes: 0, ..Preferences::default() };
        assert_eq!(auto_reset_delay(&prefs).as_secs(), 60);
    }

    fn instance(dir: &str, version: oxeye_core::version::McVersion) -> oxeye_platform::mcinstance::MinecraftInstance {
        oxeye_platform::mcinstance::MinecraftInstance {
            mc_version: Some(version),
            ..oxeye_platform::mcinstance::MinecraftInstance::new(dir.into())
        }
    }

    #[test]
    fn the_first_new_world_after_an_instance_is_detected_resets() {
        use oxeye_core::version::McVersion;
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        core.update_preferences(Preferences { auto_reset_when_changing_instance: true, ..Preferences::default() });
        let a = instance("/nonexistent/a", McVersion::Pre119);
        core.on_instance_event(InstanceEvent::ActiveInstanceChanged(a.clone()));
        core.on_instance_event(InstanceEvent::ActiveWorldChanged(WorldFile::new(a.clone(), None)));
        core.on_clipboard(parse_clipboard(THROWS[0]).unwrap());
        assert_eq!(core.model().throws().len(), 1, "detecting the instance is not a world change");
        // The first world's name is filled in silently, so this is the first event since the instance.
        core.on_instance_event(InstanceEvent::ActiveWorldChanged(WorldFile::new(a, Some("New World".into()))));
        assert!(core.model().throws().is_empty());
    }

    #[test]
    fn switching_instances_keeps_the_version_warning() {
        use oxeye_core::model::information::InformationMessageKind;
        use oxeye_core::version::McVersion;
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        let a = instance("/nonexistent/a", McVersion::Pre119);
        core.on_instance_event(InstanceEvent::ActiveInstanceChanged(a.clone()));
        core.on_instance_event(InstanceEvent::ActiveWorldChanged(WorldFile::new(a.clone(), None)));
        core.on_instance_event(InstanceEvent::ActiveWorldChanged(WorldFile::new(a, Some("World".into()))));
        let b = instance("/nonexistent/b", McVersion::Post119);
        core.on_instance_event(InstanceEvent::ActiveInstanceChanged(b.clone()));
        core.on_instance_event(InstanceEvent::ActiveWorldChanged(WorldFile::new(b, None)));
        let wrong_version =
            |core: &Core| core.model().information_messages().any(|m| m.kind == InformationMessageKind::WrongMcVersion);
        assert!(wrong_version(&core));
    }

    #[test]
    fn switching_auto_reset_on_restarts_its_timer() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        core.on_clipboard(parse_clipboard(THROWS[0]).unwrap());
        core.last_change = Instant::now().checked_sub(Duration::from_secs(120)).expect("uptime over two minutes");
        core.update_preferences(Preferences { auto_reset: true, auto_reset_minutes: 1, ..Preferences::default() });
        core.tick();
        assert_eq!(core.model().throws().len(), 1, "the idle time before the setting was on does not count");
        core.last_change = Instant::now().checked_sub(Duration::from_secs(120)).unwrap();
        core.tick();
        assert!(core.model().throws().is_empty());
    }

    #[test]
    fn the_language_changes_without_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        core.set_language("cs-CZ");
        assert_eq!(core.i18n().language().tag, "cs-CZ");
        assert_eq!(core.model().preferences().language, "cs-CZ");
        assert_eq!(core.language_revision(), 1);
        core.set_language("cs-CZ");
        core.set_language("xx-XX");
        assert_eq!(core.language_revision(), 1);
    }

    #[test]
    fn updates_are_hidden_when_notifications_are_off() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        core.set_update_available(VersionUrl { url: "u".into(), html_url: "h".into(), tag: "v9".into() });
        assert!(core.update_available().is_some());
        core.update_preferences(Preferences { check_for_updates: false, ..core.model().preferences().clone() });
        assert!(core.update_available().is_none());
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

#[cfg(test)]
mod calibration_history_tests {
    use oxeye_core::calibration::SigmaTarget;

    use super::*;
    use crate::calibration::history::CalibrationRecord;

    fn request(target: SigmaTarget, sigma: f64, crosshair: Option<f64>) -> SaveRequest {
        SaveRequest {
            target,
            sigma,
            crosshair_correction: crosshair,
            record: CalibrationRecord {
                timestamp: 1_797_811_200,
                method: "zoomed".into(),
                manual: false,
                target: target.key().into(),
                sigma,
                throws: 20,
                ci_lower: sigma * 0.9,
                ci_upper: sigma * 1.1,
                crosshair_correction: crosshair,
                previous_sigma: None,
                previous_crosshair_correction: None,
            },
        }
    }

    fn core(dir: &std::path::Path) -> Core {
        let store = PrefsStore::at(dir.join("preferences.json"));
        Core::new(Preferences::default(), Some(store), SaveStateFile::at(dir.join("state.json")), Box::new(|| {}))
    }

    #[test]
    fn restoring_a_calibration_reverts_the_sigma_and_the_crosshair_correction() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        core.save_calibration(request(SigmaTarget::Sigma, 0.02, Some(0.01)));
        core.save_calibration(request(SigmaTarget::Sigma, 0.03, None));
        core.save_calibration(request(SigmaTarget::SigmaBoat, 0.002, None));
        let prefs = core.model().preferences();
        assert_eq!((prefs.sigma, prefs.crosshair_correction, prefs.sigma_boat), (0.03, 0.01, 0.002));
        let records = core.calibration_history().records();
        assert_eq!(records[0].previous_sigma, Some(0.1f32 as f64));
        assert_eq!(records[0].previous_crosshair_correction, Some(0.0));
        assert_eq!(records[1].previous_sigma, Some(0.02f32 as f64));
        assert_eq!(records[1].previous_crosshair_correction, None, "the crosshair was not touched by this one");

        assert!(core.restore_calibration(1));
        let prefs = core.model().preferences();
        assert_eq!((prefs.sigma, prefs.crosshair_correction), (0.02, 0.01));
        assert!(core.restore_calibration(0));
        let prefs = core.model().preferences();
        assert_eq!((prefs.sigma, prefs.crosshair_correction, prefs.sigma_boat), (0.1, 0.0, 0.002));
        assert!(!core.restore_calibration(7));
    }

    #[test]
    fn old_history_files_load_and_cannot_be_restored() {
        let dir = tempfile::tempdir().unwrap();
        let old = r#"[{"timestamp":1797811200,"method":"zoomed","manual":false,"target":"sigma","sigma":0.02,"throws":20,"ci_lower":0.018,"ci_upper":0.022}]"#;
        std::fs::write(dir.path().join(HISTORY_FILE_NAME), old).unwrap();
        let mut core = core(dir.path());
        assert_eq!(core.calibration_history().records().len(), 1);
        assert!(!core.restore_calibration(0));
        core.save_calibration(request(SigmaTarget::Sigma, 0.03, None));
        let saved = std::fs::read_to_string(dir.path().join(HISTORY_FILE_NAME)).unwrap();
        assert!(saved.contains("previous_sigma"));
        assert_eq!(saved.matches("previous_sigma").count(), 1, "the old entry stays as it was");
    }
}
