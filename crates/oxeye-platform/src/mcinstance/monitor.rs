use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::provider::{ActiveInstanceProvider, InstanceEvent};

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
                        let polled = catch_unwind(AssertUnwindSafe(|| {
                            provider.lock().unwrap_or_else(PoisonError::into_inner).poll()
                        }));
                        let events = polled.unwrap_or_default();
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

    /// Runs `f` on the provider, or returns `None` if it stays busy for `patience`: identifying a new window can take
    /// seconds, and callers such as the F3+C handling must not wait for it.
    pub fn try_with_provider<R>(
        &self,
        patience: Duration,
        f: impl FnOnce(&mut dyn ActiveInstanceProvider) -> R,
    ) -> Option<R> {
        let deadline = Instant::now() + patience;
        loop {
            match self.try_provider() {
                Some(mut provider) => return Some(f(provider.as_mut())),
                None if Instant::now() >= deadline => return None,
                None => thread::sleep(Duration::from_millis(2)),
            }
        }
    }

    fn try_provider(&self) -> Option<MutexGuard<'_, Box<dyn ActiveInstanceProvider>>> {
        match self.provider.try_lock() {
            Ok(guard) => Some(guard),
            Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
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
    use crate::mcinstance::instance::{MinecraftInstance, WorldFile};
    use crate::mcinstance::provider::{ClientArea, FakeActiveInstanceProvider};

    /// Hangs in its first poll until told to go on, then panics once.
    struct StuckProvider {
        entered: mpsc::Sender<()>,
        release: Receiver<()>,
        polls: u32,
    }

    impl ActiveInstanceProvider for StuckProvider {
        fn poll(&mut self) -> Vec<InstanceEvent> {
            self.polls += 1;
            if self.polls == 1 {
                self.entered.send(()).unwrap();
                let _ = self.release.recv();
                panic!("a failing detection");
            }
            Vec::new()
        }
        fn active_instance(&self) -> Option<&MinecraftInstance> {
            None
        }
        fn active_world(&self) -> Option<&WorldFile> {
            None
        }
        fn supports_reading_active_world(&self) -> bool {
            true
        }
        fn client_area_px(&mut self) -> Option<ClientArea> {
            None
        }
    }

    #[test]
    fn a_stuck_or_panicking_detection_does_not_hold_up_others() {
        let (entered, has_entered) = mpsc::channel();
        let (go_on, release) = mpsc::channel();
        let provider = StuckProvider { entered, release, polls: 0 };
        let (monitor, _rx) = ActiveInstanceMonitor::spawn(Box::new(provider), Duration::from_millis(5));
        has_entered.recv().unwrap();
        assert_eq!(monitor.try_with_provider(Duration::from_millis(20), |_| ()), None);
        go_on.send(()).unwrap();
        assert!(monitor.try_with_provider(Duration::from_secs(5), |_| ()).is_some(), "usable after a panic");
    }

    #[test]
    fn forwards_events_and_stops_on_drop() {
        let mut fake = FakeActiveInstanceProvider::new();
        let instance = MinecraftInstance::new("/nonexistent".into());
        fake.queue_poll(vec![InstanceEvent::ActiveInstanceChanged(instance.clone())]);
        let (monitor, rx) = ActiveInstanceMonitor::spawn(Box::new(fake), Duration::from_millis(5));
        let event = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(event, InstanceEvent::ActiveInstanceChanged(instance.clone()));
        assert_eq!(
            monitor.try_with_provider(Duration::from_secs(2), |p| p.active_instance().cloned()),
            Some(Some(instance))
        );
        drop(monitor);
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
    }
}
