//! The HTTP API as a [`StatePublisher`].

use oxeye_core::model::ModelState;
use oxeye_services::api::{ApiService, CommandHandler};
use oxeye_services::i18n::{Arg, I18n};

use crate::publish::StatePublisher;

pub struct ApiPublisher {
    service: ApiService,
    /// The port that could not be bound and why.
    failure: Option<(u16, String)>,
    logged: Option<(u16, String)>,
}

impl ApiPublisher {
    pub fn new(version: &str) -> Self {
        Self::with_service(ApiService::new(version))
    }

    /// With the control endpoints, which hand their commands to `handler`.
    pub fn with_control(version: &str, handler: CommandHandler) -> Self {
        Self::with_service(ApiService::new(version).with_control(handler))
    }

    pub fn with_service(service: ApiService) -> Self {
        Self { service, failure: None, logged: None }
    }

    pub fn is_running(&self) -> bool {
        self.service.is_running()
    }
}

impl StatePublisher for ApiPublisher {
    fn publish(&mut self, model: &ModelState) {
        self.service.sync(model);
        self.failure = self
            .service
            .error()
            .filter(|_| model.preferences().enable_http_server)
            .map(|e| (e.port, e.source.to_string()));
        // Once per failure on the console, as Java did.
        if self.failure != self.logged {
            if let Some((port, reason)) = &self.failure {
                log::warn!("The HTTP API could not start on port {port}: {reason}");
            }
            self.logged = self.failure.clone();
        }
    }

    fn error(&self, i18n: &I18n) -> Option<String> {
        let (port, reason) = self.failure.as_ref()?;
        i18n.get("settings.api_port_unavailable", &[Arg::Int(i64::from(*port)), Arg::from(reason.as_str())]).ok()
    }

    fn shutdown(&mut self) {
        self.service = ApiService::new("");
    }
}
