//! Port of `ninjabrainbot.io.api`: the HTTP API v1 on port 52533 that overlays and stream tools read.
//!
//! The app owns the [`ModelState`] and calls [`ApiService::sync`] once per frame. When the model's revision changed it
//! copies the observable state into an immutable [`ApiSnapshot`] and hands it to the server threads, which render the
//! queries and push changed results to event stream subscribers. No lock is held across the app's frame: the hand-over
//! is one pointer swap and a channel wake-up.
//!
//! Like Java, event streams are only pushed to when the undoable domain state changed (a throw, a hotkey, a world
//! change), not when a preference changes derived values such as the information messages. Plain queries always
//! answer from the newest snapshot.

mod json;
mod queries;
mod server;
pub mod snapshot;

pub use queries::Query;
pub use server::ApiServer;
pub use snapshot::ApiSnapshot;

use std::io;

use oxeye_core::model::ModelState;

/// The port of `NinjabrainBotHttpServer`.
pub const DEFAULT_PORT: u16 = 52533;

/// Starts and stops the server according to the `enable_http_server` preference and feeds it snapshots.
pub struct ApiService {
    version: String,
    port: u16,
    server: Option<ApiServer>,
    start_attempted: bool,
    last_revision: u64,
    last_modifications: u64,
    error: Option<io::Error>,
}

impl ApiService {
    pub fn new(version: &str) -> Self {
        Self::with_port(version, DEFAULT_PORT)
    }

    pub fn with_port(version: &str, port: u16) -> Self {
        Self {
            version: version.to_owned(),
            port,
            server: None,
            start_attempted: false,
            last_revision: 0,
            last_modifications: 0,
            error: None,
        }
    }

    /// Call once per frame. Cheap unless the server runs and the model changed.
    pub fn sync(&mut self, model: &ModelState) {
        if model.preferences().enable_http_server {
            if !self.start_attempted {
                self.start_attempted = true;
                self.error = None;
                match ApiServer::start(self.port, &self.version, ApiSnapshot::from_model(model)) {
                    Ok(server) => {
                        self.server = Some(server);
                        self.last_revision = model.revision();
                        self.last_modifications = model.domain_modifications();
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        } else {
            self.start_attempted = false;
            self.server = None;
        }
        if let Some(server) = &self.server {
            if model.revision() != self.last_revision {
                self.last_revision = model.revision();
                let modified = model.domain_modifications() != self.last_modifications;
                self.last_modifications = model.domain_modifications();
                server.publish(ApiSnapshot::from_model(model), modified);
            }
        }
    }

    pub fn is_running(&self) -> bool {
        self.server.is_some()
    }

    /// Why the server could not start (for example the port is taken), as Java's `error` field.
    pub fn error(&self) -> Option<&io::Error> {
        self.error.as_ref()
    }

    pub fn server(&self) -> Option<&ApiServer> {
        self.server.as_ref()
    }
}
