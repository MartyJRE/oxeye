use std::collections::HashMap;
use std::path::PathBuf;

use oxeye_core::version::McVersion;

use super::instance::{MinecraftInstance, WorldFile};
use super::provider::{ActiveInstanceProvider, ClientArea, InstanceEvent};
use super::saves::{SavesReader, WatcherFactory};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForegroundWindow {
    pub pid: u32,
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifiedInstance {
    pub minecraft_dir: PathBuf,
    pub version: Option<McVersion>,
}

/// The OS-specific half of instance detection.
pub trait PlatformProbe: Send {
    /// The focused window's process, or `None` if it can't be determined right now.
    fn foreground(&mut self) -> Option<ForegroundWindow>;

    /// Decides whether the window belongs to a Minecraft process and where its game directory is. Called at most
    /// [`MAX_ATTEMPTS`] times per window and title, because it may spawn processes.
    fn identify(&mut self, window: &ForegroundWindow) -> Option<IdentifiedInstance>;

    fn client_area_px(&mut self, pid: u32) -> Option<ClientArea>;
}

/// Java examines a process once per focus change, which misses a game that was focused before its window had its
/// title or its files were in place.
pub const MAX_ATTEMPTS: u32 = 10;

/// Port of the polling loop shared by `WindowsActiveInstanceListener` and `MacActiveInstanceListener`.
pub struct InstanceTracker<P: PlatformProbe> {
    probe: P,
    instances: HashMap<PathBuf, MinecraftInstance>,
    last_foreground: Option<ForegroundWindow>,
    identified: bool,
    attempts: u32,
    active: Option<MinecraftInstance>,
    active_pid: Option<u32>,
    saves: SavesReader,
}

impl<P: PlatformProbe> InstanceTracker<P> {
    pub fn new(probe: P, watcher_factory: WatcherFactory) -> Self {
        Self {
            probe,
            instances: HashMap::new(),
            last_foreground: None,
            identified: false,
            attempts: 0,
            active: None,
            active_pid: None,
            saves: SavesReader::new(watcher_factory),
        }
    }

    fn poll_foreground(&mut self) -> Vec<InstanceEvent> {
        let Some(window) = self.probe.foreground() else { return Vec::new() };
        let same_process = self.last_foreground.as_ref().is_some_and(|last| last.pid == window.pid);
        if same_process && self.identified {
            return Vec::new();
        }
        if self.last_foreground.as_ref() != Some(&window) {
            self.last_foreground = Some(window.clone());
            self.attempts = 0;
        }
        self.identified = false;
        if self.attempts >= MAX_ATTEMPTS {
            return Vec::new();
        }
        self.attempts += 1;

        let Some(identified) = self.probe.identify(&window) else { return Vec::new() };
        self.identified = true;
        let instance = self
            .instances
            .entry(identified.minecraft_dir.clone())
            .or_insert_with(|| MinecraftInstance::new(identified.minecraft_dir));
        if instance.mc_version.is_none() {
            instance.mc_version = identified.version;
        }
        let instance = instance.clone();
        self.active_pid = Some(window.pid);
        if self.active.as_ref() == Some(&instance) {
            return Vec::new();
        }
        log::info!(
            "Minecraft instance: {} (version {:?}, ranked: {})",
            instance.minecraft_dir.display(),
            instance.mc_version,
            instance.is_ranked
        );
        self.active = Some(instance.clone());
        let mut events = vec![InstanceEvent::ActiveInstanceChanged(instance.clone())];
        events.extend(self.saves.on_active_instance_changed(&instance));
        events
    }
}

impl<P: PlatformProbe> ActiveInstanceProvider for InstanceTracker<P> {
    fn poll(&mut self) -> Vec<InstanceEvent> {
        let mut events = self.saves.poll();
        events.extend(self.poll_foreground());
        events
    }

    fn active_instance(&self) -> Option<&MinecraftInstance> {
        self.active.as_ref()
    }

    fn active_world(&self) -> Option<&WorldFile> {
        self.saves.active_world()
    }

    fn supports_reading_active_world(&self) -> bool {
        true
    }

    fn client_area_px(&mut self) -> Option<ClientArea> {
        let pid = self.active_pid?;
        self.probe.client_area_px(pid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcinstance::provider::PixelSize;
    use std::collections::VecDeque;
    use std::io;

    #[derive(Default)]
    struct FakeProbe {
        foreground: VecDeque<Option<ForegroundWindow>>,
        known: HashMap<u32, IdentifiedInstance>,
        identify_calls: Vec<u32>,
    }

    impl PlatformProbe for FakeProbe {
        fn foreground(&mut self) -> Option<ForegroundWindow> {
            self.foreground.pop_front().flatten()
        }
        fn identify(&mut self, window: &ForegroundWindow) -> Option<IdentifiedInstance> {
            self.identify_calls.push(window.pid);
            self.known.get(&window.pid).cloned()
        }
        fn client_area_px(&mut self, pid: u32) -> Option<ClientArea> {
            Some(ClientArea { size: PixelSize { width: pid, height: 1 }, exact: true })
        }
    }

    fn win(pid: u32) -> Option<ForegroundWindow> {
        Some(ForegroundWindow { pid, title: None })
    }

    fn tracker(probe: FakeProbe) -> InstanceTracker<FakeProbe> {
        InstanceTracker::new(probe, Box::new(|_| Err(io::Error::other("no watcher"))))
    }

    #[test]
    fn switching_between_instances_and_other_apps() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let mut probe = FakeProbe::default();
        probe.known.insert(1, IdentifiedInstance { minecraft_dir: a.path().into(), version: Some(McVersion::Pre119) });
        probe.known.insert(3, IdentifiedInstance { minecraft_dir: b.path().into(), version: None });
        probe.foreground.extend([win(1), win(1), win(2), win(3), None, win(1)]);
        let mut t = tracker(probe);

        let first = t.poll();
        assert!(
            matches!(&first[0], InstanceEvent::ActiveInstanceChanged(i) if i.mc_version == Some(McVersion::Pre119))
        );
        assert!(t.poll().is_empty(), "same pid is not re-identified");
        assert!(t.poll().is_empty(), "non-minecraft window keeps the previous instance");
        assert_eq!(t.active_instance().unwrap().minecraft_dir, a.path());

        assert!(matches!(&t.poll()[0], InstanceEvent::ActiveInstanceChanged(i) if i.minecraft_dir == b.path()));
        assert_eq!(t.client_area_px().unwrap().size.width, 3);
        assert!(t.poll().is_empty());
        let back = t.poll();
        assert!(matches!(&back[0], InstanceEvent::ActiveInstanceChanged(i) if i.minecraft_dir == a.path()));
        assert_eq!(t.probe.identify_calls, vec![1, 2, 3, 1]);
    }

    #[test]
    fn an_unidentified_window_is_tried_again_but_not_forever() {
        let a = tempfile::tempdir().unwrap();
        let mut probe = FakeProbe::default();
        probe.foreground.extend(std::iter::repeat_n(win(1), 3));
        let mut t = tracker(probe);
        t.poll();
        assert!(t.poll().is_empty());
        t.probe.known.insert(1, IdentifiedInstance { minecraft_dir: a.path().into(), version: None });
        assert!(!t.poll().is_empty(), "found once its files are in place");

        t.probe.foreground.extend(std::iter::repeat_n(win(2), 50));
        t.probe.identify_calls.clear();
        for _ in 0..50 {
            t.poll();
        }
        assert_eq!(t.probe.identify_calls.len(), MAX_ATTEMPTS as usize);
        t.probe.foreground.push_back(Some(ForegroundWindow { pid: 2, title: Some("Minecraft 1.16.1".into()) }));
        t.poll();
        assert_eq!(t.probe.identify_calls.len(), MAX_ATTEMPTS as usize + 1, "a new title is a new chance");
    }

    #[test]
    fn relaunch_in_same_directory_updates_pid_without_event() {
        let a = tempfile::tempdir().unwrap();
        let mut probe = FakeProbe::default();
        for pid in [1, 5] {
            probe.known.insert(pid, IdentifiedInstance { minecraft_dir: a.path().into(), version: None });
        }
        probe.foreground.extend([win(1), win(5)]);
        let mut t = tracker(probe);
        assert!(!t.poll().is_empty());
        assert!(t.poll().is_empty());
        assert_eq!(t.client_area_px().unwrap().size.width, 5);
    }

    #[test]
    fn version_is_filled_once() {
        let a = tempfile::tempdir().unwrap();
        let mut probe = FakeProbe::default();
        probe.known.insert(1, IdentifiedInstance { minecraft_dir: a.path().into(), version: None });
        probe.known.insert(2, IdentifiedInstance { minecraft_dir: a.path().into(), version: Some(McVersion::Post119) });
        probe.foreground.extend([win(1), win(2)]);
        let mut t = tracker(probe);
        t.poll();
        assert_eq!(t.active_instance().unwrap().mc_version, None);
        let events = t.poll();
        assert_eq!(t.active_instance().unwrap().mc_version, Some(McVersion::Post119));
        assert!(matches!(events[0], InstanceEvent::ActiveInstanceChanged(_)));
    }
}
