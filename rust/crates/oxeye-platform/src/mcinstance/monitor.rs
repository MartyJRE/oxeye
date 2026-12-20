use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::provider::{ActiveInstanceProvider, ClientArea, InstanceEvent};

pub const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// Runs a provider on its own thread (the "Active instance listener" thread of the Java version) and forwards
/// its events over a channel. Dropping the monitor stops the thread.
pub struct ActiveInstanceMonitor {
    provider: Arc<Mutex<Box<dyn ActiveInstanceProvider>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ActiveInstanceMonitor {
    pub fn spawn(provider: Box<dyn ActiveInstanceProvider>, interval: Duration) -> (Self, Receiver<InstanceEvent>) {
        let provider = Arc::new(Mutex::new(provider));
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let thread = {
            let (provider, stop) = (provider.clone(), stop.clone());
            thread::Builder::new()
                .name("Active instance listener".into())
                .spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        let events = provider.lock().unwrap().poll();
                        for event in events {
                            if tx.send(event).is_err() {
                                return;
                            }
                        }
                        thread::sleep(interval);
                    }
                })
                .expect("failed to spawn the active instance listener thread")
        };
        (Self { provider, stop, thread: Some(thread) }, rx)
    }

    pub fn client_area_px(&self) -> Option<ClientArea> {
        self.provider.lock().unwrap().client_area_px()
    }

    pub fn with_provider<R>(&self, f: impl FnOnce(&mut dyn ActiveInstanceProvider) -> R) -> R {
        f(self.provider.lock().unwrap().as_mut())
    }
}

impl Drop for ActiveInstanceMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcinstance::instance::MinecraftInstance;
    use crate::mcinstance::provider::FakeActiveInstanceProvider;

    #[test]
    fn forwards_events_and_stops_on_drop() {
        let mut fake = FakeActiveInstanceProvider::new();
        let instance = MinecraftInstance::new("/nonexistent".into());
        fake.queue_poll(vec![InstanceEvent::ActiveInstanceChanged(instance.clone())]);
        let (monitor, rx) = ActiveInstanceMonitor::spawn(Box::new(fake), Duration::from_millis(5));
        let event = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(event, InstanceEvent::ActiveInstanceChanged(instance.clone()));
        assert_eq!(monitor.with_provider(|p| p.active_instance().cloned()), Some(instance));
        drop(monitor);
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
    }
}
