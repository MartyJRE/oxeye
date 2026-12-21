//! Where the HTTP API (`oxeye-services::api`) plugs in. Register an implementation with
//! [`Core::add_publisher`](crate::core::Core::add_publisher) in `main.rs`; it is called after every change of the
//! model, on whichever thread caused it.

use oxeye_core::model::ModelState;
use oxeye_core::preferences::Preferences;
use oxeye_services::i18n::I18n;

pub trait StatePublisher: Send {
    /// The model changed. Read what the API serves from it; do not block for long.
    fn publish(&mut self, model: &ModelState);

    /// Preferences changed, for example `enable_http_server` was toggled.
    fn preferences_changed(&mut self, _preferences: &Preferences) {}

    /// Something the user should be told about, such as the port being taken.
    fn error(&self, _i18n: &I18n) -> Option<String> {
        None
    }

    /// The app is exiting.
    fn shutdown(&mut self) {}
}
