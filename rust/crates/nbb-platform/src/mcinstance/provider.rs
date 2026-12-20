use std::collections::VecDeque;

use super::instance::{MinecraftInstance, WorldFile};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstanceEvent {
    /// A different Minecraft instance (game directory) became the focused one.
    ActiveInstanceChanged(MinecraftInstance),
    /// A new world became active. Not sent when the first world name of a fresh instance is learned.
    ActiveWorldChanged(WorldFile),
    /// The active world's save folder was touched (the auto-reset trigger). Never sent for ranked instances.
    ActiveWorldModified(WorldFile),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientArea {
    /// Size of the drawable area in physical pixels.
    pub size: PixelSize,
    /// `false` when the platform can't report the client area directly and the title bar had to be estimated.
    pub exact: bool,
}

/// Replaces `IActiveInstanceProvider`. Instead of observables, state changes are returned from [`poll`].
///
/// [`poll`]: ActiveInstanceProvider::poll
pub trait ActiveInstanceProvider: Send {
    /// One iteration of the Java listener thread (call roughly every 500 ms): saves folder first, then the
    /// foreground window.
    fn poll(&mut self) -> Vec<InstanceEvent>;

    fn active_instance(&self) -> Option<&MinecraftInstance>;

    fn active_world(&self) -> Option<&WorldFile>;

    fn supports_reading_active_world(&self) -> bool;

    /// Client-area size of the active instance's window in physical pixels, or `None` if there is no active
    /// instance or the window could not be found.
    fn client_area_px(&mut self) -> Option<ClientArea>;

    /// `fov` and other `options.txt` values of the active instance.
    fn active_options(&self) -> Option<super::options::Options> {
        self.active_instance()?.read_options()
    }
}

/// Used where the OS is unsupported or setup failed; never reports anything.
#[derive(Debug, Default)]
pub struct UnsupportedActiveInstanceProvider;

impl ActiveInstanceProvider for UnsupportedActiveInstanceProvider {
    fn poll(&mut self) -> Vec<InstanceEvent> {
        Vec::new()
    }
    fn active_instance(&self) -> Option<&MinecraftInstance> {
        None
    }
    fn active_world(&self) -> Option<&WorldFile> {
        None
    }
    fn supports_reading_active_world(&self) -> bool {
        false
    }
    fn client_area_px(&mut self) -> Option<ClientArea> {
        None
    }
}

/// Scriptable provider for tests of code that consumes instance events.
#[derive(Debug, Default)]
pub struct FakeActiveInstanceProvider {
    pub instance: Option<MinecraftInstance>,
    pub world: Option<WorldFile>,
    pub client_area: Option<ClientArea>,
    pub supports_world: bool,
    queued: VecDeque<Vec<InstanceEvent>>,
}

impl FakeActiveInstanceProvider {
    pub fn new() -> Self {
        Self { supports_world: true, ..Self::default() }
    }

    /// The next `poll()` returns these events (one batch per poll) and applies them to the reported state.
    pub fn queue_poll(&mut self, events: Vec<InstanceEvent>) {
        self.queued.push_back(events);
    }
}

impl ActiveInstanceProvider for FakeActiveInstanceProvider {
    fn poll(&mut self) -> Vec<InstanceEvent> {
        let events = self.queued.pop_front().unwrap_or_default();
        for event in &events {
            match event {
                InstanceEvent::ActiveInstanceChanged(i) => self.instance = Some(i.clone()),
                InstanceEvent::ActiveWorldChanged(w) | InstanceEvent::ActiveWorldModified(w) => {
                    self.world = Some(w.clone())
                }
            }
        }
        events
    }
    fn active_instance(&self) -> Option<&MinecraftInstance> {
        self.instance.as_ref()
    }
    fn active_world(&self) -> Option<&WorldFile> {
        self.world.as_ref()
    }
    fn supports_reading_active_world(&self) -> bool {
        self.supports_world
    }
    fn client_area_px(&mut self) -> Option<ClientArea> {
        self.client_area
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_applies_queued_events() {
        let mut fake = FakeActiveInstanceProvider::new();
        let instance = MinecraftInstance::new("/nonexistent/.minecraft".into());
        fake.queue_poll(vec![InstanceEvent::ActiveInstanceChanged(instance.clone())]);
        assert!(fake.active_instance().is_none());
        assert_eq!(fake.poll().len(), 1);
        assert_eq!(fake.active_instance(), Some(&instance));
        assert!(fake.poll().is_empty());
        assert!(fake.active_options().is_none());
    }
}
