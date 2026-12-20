//! The HTTP API as a [`StatePublisher`].

use oxeye_core::model::ModelState;
use oxeye_services::api::ApiService;

use crate::publish::StatePublisher;

pub struct ApiPublisher {
    service: ApiService,
    reported: Option<String>,
}

impl ApiPublisher {
    pub fn new(version: &str) -> Self {
        Self { service: ApiService::new(version), reported: None }
    }

    pub fn with_service(service: ApiService) -> Self {
        Self { service, reported: None }
    }

    pub fn is_running(&self) -> bool {
        self.service.is_running()
    }
}

impl StatePublisher for ApiPublisher {
    fn publish(&mut self, model: &ModelState) {
        self.service.sync(model);
        let message = self
            .service
            .error()
            .filter(|_| model.preferences().enable_http_server)
            .map(|e| format!("The HTTP API could not start: {e}"));
        // Java only logs it, so do the same once per failure.
        if message != self.reported {
            if let Some(message) = &message {
                eprintln!("{message}");
            }
            self.reported = message;
        }
    }

    fn error(&self) -> Option<String> {
        self.reported.clone()
    }

    fn shutdown(&mut self) {
        self.service = ApiService::new("");
    }
}
