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

mod control;
mod json;
mod queries;
mod server;
pub mod snapshot;

pub use control::{ApiCommand, CommandHandler, Control};
pub use queries::Query;
pub use server::ApiServer;
pub use snapshot::ApiSnapshot;

use std::io;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use oxeye_core::model::ModelState;

/// The port of `NinjabrainBotHttpServer`, and the default of the `http_port` preference.
pub const DEFAULT_PORT: u16 = 52533;

/// The server could not listen on the configured port.
#[derive(Debug)]
pub struct StartError {
    pub port: u16,
    pub source: io::Error,
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "port {}: {}", self.port, self.source)
    }
}

/// Starts and stops the server according to the `enable_http_server`, `http_port` and `api_local_only` preferences
/// and feeds it snapshots. Changing the port or the bind address restarts the server.
pub struct ApiService {
    version: String,
    /// Replaces the `http_port` preference; for tests that need an ephemeral port.
    port_override: Option<u16>,
    control: Option<Control>,
    server: Option<ApiServer>,
    /// The address of the last start attempt, so that a failed start is not retried every frame.
    attempted: Option<(IpAddr, u16)>,
    last_revision: u64,
    last_modifications: u64,
    error: Option<StartError>,
}

impl ApiService {
    pub fn new(version: &str) -> Self {
        Self::build(version, None)
    }

    pub fn with_port(version: &str, port: u16) -> Self {
        Self::build(version, Some(port))
    }

    fn build(version: &str, port_override: Option<u16>) -> Self {
        Self {
            version: version.to_owned(),
            port_override,
            control: None,
            server: None,
            attempted: None,
            last_revision: 0,
            last_modifications: 0,
            error: None,
        }
    }

    /// Serves the control endpoints, handing commands to `handler`, while `api_allow_control` is on.
    pub fn with_control(mut self, handler: CommandHandler) -> Self {
        self.control = Some(Control { handler, allowed: Arc::new(AtomicBool::new(false)) });
        self
    }

    fn wanted_port(&self, model: &ModelState) -> u16 {
        self.port_override.unwrap_or_else(|| u16::try_from(model.preferences().http_port).unwrap_or(DEFAULT_PORT))
    }

    /// All interfaces like Java, or loopback only with `api_local_only`.
    fn wanted_ip(model: &ModelState) -> IpAddr {
        if model.preferences().api_local_only {
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        } else {
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        }
    }

    /// Call once per frame. Cheap unless the server runs and the model changed. Control follows the effective
    /// preferences, so verified-run mode switches it off.
    pub fn sync(&mut self, model: &ModelState) {
        if let Some(control) = &self.control {
            control.allowed.store(model.effective_preferences().api_allow_control, Ordering::SeqCst);
        }
        if model.preferences().enable_http_server {
            let (ip, port) = (Self::wanted_ip(model), self.wanted_port(model));
            if self.attempted != Some((ip, port)) {
                self.attempted = Some((ip, port));
                self.server = None;
                self.error = None;
                let snapshot = ApiSnapshot::from_model(model);
                match ApiServer::start_on(ip, port, &self.version, snapshot, self.control.clone()) {
                    Ok(server) => {
                        self.server = Some(server);
                        self.last_revision = model.revision();
                        self.last_modifications = model.domain_modifications();
                    }
                    Err(source) => self.error = Some(StartError { port, source }),
                }
            }
        } else {
            self.attempted = None;
            self.server = None;
            self.error = None;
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
    pub fn error(&self) -> Option<&StartError> {
        self.error.as_ref()
    }

    pub fn server(&self) -> Option<&ApiServer> {
        self.server.as_ref()
    }
}
