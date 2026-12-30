//! Hours of use in half a minute: random inputs, setting changes, open windows and failures. At the end everything
//! must still work.

mod support;

use std::time::{Duration, Instant};

use egui_kittest::Harness;
use oxeye_app::app::NinjabrainApp;
use oxeye_app::assets::Icons;
use oxeye_app::settings::Tab;
use oxeye_core::health::{self, Beat};
use oxeye_core::preferences::{MainViewType, Preferences, SizeSetting};
use oxeye_input::HotkeyAction;
use support::{test_preferences, TestApp, HOTKEYS};

const DURATION: Duration = Duration::from_secs(25);

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn change_a_setting(random: &mut Random, p: &mut Preferences) {
    match random.below(9) {
        0 => p.theme = 1 + random.below(3) as i32,
        1 => p.size = [SizeSetting::Small, SizeSetting::Medium, SizeSetting::Large][random.below(3)],
        2 => p.view = [MainViewType::Basic, MainViewType::Detailed][random.below(2)],
        3 => p.debug_mode ^= true,
        4 => p.show_angle_updates ^= true,
        5 => p.alt_clipboard_reader ^= true,
        6 => p.auto_reset ^= true,
        7 => p.use_alt_std ^= true,
        _ => p.auto_reset_when_changing_instance ^= true,
    }
}

const TABS: [Tab; 7] = [Tab::Setup, Tab::Basic, Tab::Advanced, Tab::Theme, Tab::Hotkeys, Tab::Overlay, Tab::Optional];

#[test]
fn inputs_and_windows_still_work_after_a_long_session() {
    let preferences = Preferences { sigma: 0.01, ..test_preferences() };
    let mut game = TestApp::start_polling_every(Duration::from_millis(1), preferences);
    let mut random = Random(0x0E1E_5EED);
    let mut app: Option<NinjabrainApp> = None;
    let (core, requests) = (game.core.clone(), game.requests.clone());
    let mut open_tab: Option<Option<Tab>> = None;

    let started = Instant::now();
    let mut steps = 0u32;
    let mut frames = 0u32;
    let (mut positions, mut failures) = (0u32, 0u32);
    let wanted_tab = std::cell::RefCell::new(&mut open_tab);
    let mut harness = Harness::builder().with_size(egui::vec2(900.0, 900.0)).build_ui(|ui| {
        let app = app.get_or_insert_with(|| {
            let icons = Icons::load(ui.ctx());
            NinjabrainApp::new(core.clone(), icons, requests.clone(), egui::vec2(320.0, 300.0))
        });
        if let Some(tab) = wanted_tab.borrow_mut().take() {
            match (tab, &mut app.children().settings) {
                (Some(tab), Some(window)) => window.tab = tab,
                (Some(_), None) | (None, Some(_)) => app.children().open_settings(),
                (None, None) => {}
            }
        }
        app.show(ui);
        frames += 1;
    });

    while started.elapsed() < DURATION {
        steps += 1;
        match random.below(100) {
            0..=54 => {
                game.f3c();
                positions += 1;
            }
            55..=84 => game.hotkey(HOTKEYS[random.below(HOTKEYS.len())].0),
            85..=89 => {
                let name = format!("instance-{}", random.below(5));
                game.focus_instance(&name, Some("New World"));
            }
            90..=94 => {
                let mut core = game.core();
                let mut preferences = core.model().preferences().clone();
                change_a_setting(&mut random, &mut preferences);
                core.update_preferences(preferences);
            }
            95..=96 => **wanted_tab.borrow_mut() = Some((random.below(3) > 0).then(|| TABS[random.below(TABS.len())])),
            97 => game.copy("something else"),
            98 => game.poison_listener(),
            _ => {
                failures += 1;
                game.failures.set_all(true);
                game.f3c();
                game.hotkey(HotkeyAction::Reset);
                std::thread::sleep(Duration::from_millis(10));
                game.failures.set_all(false);
            }
        }
        if steps.is_multiple_of(5) {
            // The publisher failing inside a frame would be a crash of the window, which no thread guard is for.
            harness.step();
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    drop(harness);

    println!("{steps} steps, {positions} positions, {failures} failures, {frames} frames");
    let understood = health::read(Beat::F3cUnderstood).count;
    println!("{understood} positions read");
    assert!(positions > 500, "only {positions} positions");
    // Some are overwritten by the next one before they are read, and the alternative reader waits for the game.
    assert!(understood > u64::from(positions) / 4, "only {understood} of {positions} positions were read");
    assert!(failures > 5);
    assert!(health::read(Beat::CaughtPanic).count > 0, "the failures were real");

    let mut preferences = game.core().model().preferences().clone();
    preferences.alt_clipboard_reader = false;
    preferences.auto_reset_when_changing_instance = false;
    game.core().update_preferences(preferences);
    game.wait_until("queued hotkeys are done", |_| true);
    std::thread::sleep(Duration::from_millis(500));
    if game.core().model().locked() {
        game.hotkey(HotkeyAction::Lock);
        game.wait_until("unlocking", |c| !c.model().locked());
    }
    game.assert_inputs_work("after the long session");
    let stalled: Vec<_> = health::read_all().into_iter().filter(health::Reading::is_stalled).collect();
    assert!(stalled.is_empty(), "{stalled:?}");
}
