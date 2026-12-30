//! No failure may end an input for good.

mod support;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use oxeye_core::preferences::Preferences;
use oxeye_input::HotkeyAction;
use oxeye_services::api::ApiCommand;
use support::{test_preferences, Failures, TestApp};

fn fail_for_a_while(app: &mut TestApp, flag: impl Fn(&Failures) -> &AtomicBool) {
    flag(&app.failures).store(true, Ordering::SeqCst);
    app.f3c();
    app.hotkey(HotkeyAction::Reset);
    app.focus_instance("while-failing", None);
    std::thread::sleep(Duration::from_millis(700));
    flag(&app.failures).store(false, Ordering::SeqCst);
}

#[test]
fn inputs_work_after_a_failing_handler() {
    let mut app = TestApp::start(test_preferences());
    app.assert_inputs_work("at first");
    fail_for_a_while(&mut app, |f| &f.publisher);
    app.assert_inputs_work("after a handler failed");
}

#[test]
fn inputs_work_after_the_clipboard_failed() {
    let mut app = TestApp::start(test_preferences());
    fail_for_a_while(&mut app, |f| &f.clipboard);
    app.assert_inputs_work("after the clipboard failed");
}

#[test]
fn inputs_work_after_the_instance_detection_failed() {
    let mut app = TestApp::start(test_preferences());
    fail_for_a_while(&mut app, |f| &f.instance_poll);
    app.assert_inputs_work("after the instance detection failed");
}

#[test]
fn an_f3c_is_not_lost_when_the_window_size_cannot_be_read() {
    let mut app = TestApp::start(test_preferences());
    app.failures.window_size.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(100));
    app.assert_inputs_work("while the window size fails");
}

#[test]
fn hotkeys_work_with_a_poisoned_listener() {
    let mut app = TestApp::start(test_preferences());
    app.poison_listener();
    app.assert_inputs_work("after the listener was poisoned");
    let mut preferences: Preferences = app.core().model().preferences().clone();
    preferences.hotkey_undo_code = preferences.hotkey_reset_code;
    preferences.hotkey_reset_code = -1;
    app.core().update_preferences(preferences);
    app.hotkey(HotkeyAction::Undo);
    app.wait_until("a changed binding is used", |c| c.model().throws()[0].correction_increments == 0);
}

#[test]
fn the_ticker_survives_a_failing_api_command() {
    let mut app = TestApp::start(Preferences { api_allow_control: true, ..test_preferences() });
    let handler = app.core().api_command_handler();
    app.f3c();
    app.wait_until("a throw", |c| c.model().throws().len() == 1);
    app.failures.publisher.store(true, Ordering::SeqCst);
    handler(ApiCommand::Hotkey(oxeye_core::model::input_data::Hotkey::Increment));
    std::thread::sleep(Duration::from_millis(200));
    app.failures.publisher.store(false, Ordering::SeqCst);
    handler(ApiCommand::Hotkey(oxeye_core::model::input_data::Hotkey::Reset));
    app.wait_until("the API reset", |c| c.model().throws().is_empty());
}
