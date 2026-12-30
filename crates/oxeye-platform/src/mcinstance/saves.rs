use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::SystemTime;

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use super::instance::{MinecraftInstance, WorldFile};
use super::provider::InstanceEvent;

/// Source of "something in this saves folder was modified" notifications, as world folder names.
pub trait SavesWatcher: Send {
    fn drain(&mut self) -> Vec<String>;
}

pub type WatcherFactory = Box<dyn FnMut(&Path) -> io::Result<Box<dyn SavesWatcher>> + Send>;

pub fn notify_watcher_factory() -> WatcherFactory {
    Box::new(|saves_dir| Ok(Box::new(NotifyWatcher::new(saves_dir)?)))
}

struct NotifyWatcher {
    saves_dirs: Vec<PathBuf>,
    rx: Receiver<notify::Result<notify::Event>>,
    _watcher: RecommendedWatcher,
}

impl NotifyWatcher {
    fn new(saves_dir: &Path) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let mut watcher = notify::recommended_watcher(move |event| {
            let _ = tx.send(event);
        })
        .map_err(io::Error::other)?;
        watcher.watch(saves_dir, RecursiveMode::NonRecursive).map_err(io::Error::other)?;
        // FSEvents reports resolved paths (/private/var/... for /var/...), while on Windows canonicalize() adds a
        // verbatim \\?\ prefix that events lack, so match against both forms.
        let mut saves_dirs = vec![saves_dir.to_owned()];
        if let Ok(canonical) = saves_dir.canonicalize() {
            if canonical != saves_dir {
                saves_dirs.push(canonical);
            }
        }
        Ok(Self { saves_dirs, rx, _watcher: watcher })
    }
}

impl SavesWatcher for NotifyWatcher {
    fn drain(&mut self) -> Vec<String> {
        let mut names = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            let Ok(event) = event else { continue };
            if !matches!(event.kind, EventKind::Modify(_) | EventKind::Create(_)) {
                continue;
            }
            for path in event.paths {
                let Some(relative) = self.saves_dirs.iter().find_map(|dir| path.strip_prefix(dir).ok()) else {
                    continue;
                };
                if let Some(first) = relative.components().next() {
                    names.push(first.as_os_str().to_string_lossy().into_owned());
                }
            }
        }
        names
    }
}

struct Watched {
    instance_dir: PathBuf,
    saves_dir: PathBuf,
    existed: bool,
    created: Option<SystemTime>,
    watcher: Box<dyn SavesWatcher>,
}

impl Watched {
    fn new(instance: &MinecraftInstance, watcher: Box<dyn SavesWatcher>) -> Self {
        let saves_dir = instance.saves_dir.clone();
        Self {
            instance_dir: instance.minecraft_dir.clone(),
            existed: saves_dir.is_dir(),
            created: creation_time(&saves_dir),
            saves_dir,
            watcher,
        }
    }

    /// Whether the watched folder was deleted, after which the watcher stays silent even if it is created again.
    fn is_gone(&self) -> bool {
        self.existed && (!self.saves_dir.is_dir() || creation_time(&self.saves_dir) != self.created)
    }
}

/// `None` where the filesystem doesn't record it.
fn creation_time(dir: &Path) -> Option<SystemTime> {
    dir.metadata().ok()?.created().ok()
}

/// Port of `SavesReader`: follows the active instance's saves folder and tracks which world is current.
pub struct SavesReader {
    factory: WatcherFactory,
    watched: Option<Watched>,
    active_world: Option<WorldFile>,
}

impl SavesReader {
    pub fn new(factory: WatcherFactory) -> Self {
        Self { factory, watched: None, active_world: None }
    }

    pub fn active_world(&self) -> Option<&WorldFile> {
        self.active_world.as_ref()
    }

    pub fn on_active_instance_changed(&mut self, instance: &MinecraftInstance) -> Vec<InstanceEvent> {
        if let Some(watched) = &self.watched {
            if watched.instance_dir == instance.minecraft_dir {
                return Vec::new();
            }
        }
        self.watched = None;
        match (self.factory)(&instance.saves_dir) {
            Ok(watcher) => self.watched = Some(Watched::new(instance, watcher)),
            Err(e) => log::warn!("Cannot watch {}: {e}", instance.saves_dir.display()),
        }
        let world = WorldFile::new(instance.clone(), None);
        self.active_world = Some(world.clone());
        let mut events = vec![InstanceEvent::ActiveWorldChanged(world)];
        events.extend(self.on_world_file_modified());
        events
    }

    /// A fresh instance has no saves folder until the game creates it, which is after its window got focus.
    fn watch_once_the_saves_folder_exists(&mut self) {
        let Some(instance) = self.active_world.as_ref().map(|world| &world.instance) else { return };
        if !instance.saves_dir.is_dir() {
            return;
        }
        if let Ok(watcher) = (self.factory)(&instance.saves_dir) {
            self.watched = Some(Watched::new(instance, watcher));
        }
    }

    pub fn poll(&mut self) -> Vec<InstanceEvent> {
        if self.watched.as_ref().is_some_and(Watched::is_gone) {
            self.watched = None;
        }
        if self.watched.is_none() {
            self.watch_once_the_saves_folder_exists();
        }
        let Some(watched) = &mut self.watched else { return Vec::new() };
        // Like the Java code, at most one modification is handled per poll.
        match watched.watcher.drain().into_iter().next() {
            Some(world_name) => self.on_saves_modified(&world_name),
            None => Vec::new(),
        }
    }

    pub(crate) fn on_saves_modified(&mut self, world_name: &str) -> Vec<InstanceEvent> {
        let mut events = Vec::new();
        let (Some(watched), Some(active)) = (&self.watched, &mut self.active_world) else { return events };
        let differs =
            active.instance.minecraft_dir != watched.instance_dir || active.name.as_deref() != Some(world_name);
        if differs {
            if active.name.is_none() {
                // The first name found for a fresh world is not a world change (matches Java's ObservableField,
                // which sees the same object and stays silent).
                active.name = Some(world_name.to_owned());
            } else {
                *active = WorldFile::new(active.instance.clone(), Some(world_name.to_owned()));
                events.push(InstanceEvent::ActiveWorldChanged(active.clone()));
            }
        }
        events.extend(self.on_world_file_modified());
        events
    }

    fn on_world_file_modified(&mut self) -> Option<InstanceEvent> {
        let active = self.active_world.as_mut()?;
        if active.instance.is_ranked {
            return None;
        }
        if !active.has_entered_end && active.end_has_been_entered() {
            active.has_entered_end = true;
        }
        Some(InstanceEvent::ActiveWorldModified(active.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::{Arc, Mutex};

    struct Scripted(Arc<Mutex<Vec<String>>>);
    impl SavesWatcher for Scripted {
        fn drain(&mut self) -> Vec<String> {
            std::mem::take(&mut self.0.lock().unwrap())
        }
    }

    fn scripted_reader() -> (SavesReader, Arc<Mutex<Vec<String>>>) {
        let queue = Arc::new(Mutex::new(Vec::new()));
        let q = queue.clone();
        (SavesReader::new(Box::new(move |_| Ok(Box::new(Scripted(q.clone()))))), queue)
    }

    fn kinds(events: &[InstanceEvent]) -> Vec<&'static str> {
        events
            .iter()
            .map(|e| match e {
                InstanceEvent::ActiveInstanceChanged(_) => "instance",
                InstanceEvent::ActiveWorldChanged(_) => "world",
                InstanceEvent::ActiveWorldModified(_) => "modified",
            })
            .collect()
    }

    #[test]
    fn a_recreated_saves_folder_is_watched_again() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        fs::create_dir(&saves).unwrap();
        let watches = Arc::new(Mutex::new(0));
        let count = watches.clone();
        let mut reader = SavesReader::new(Box::new(move |_| {
            *count.lock().unwrap() += 1;
            Ok(Box::new(Scripted(Arc::default())))
        }));
        reader.on_active_instance_changed(&MinecraftInstance::new(dir.path().to_owned()));
        reader.poll();
        assert_eq!(*watches.lock().unwrap(), 1);

        fs::remove_dir(&saves).unwrap();
        reader.poll();
        fs::create_dir(&saves).unwrap();
        reader.poll();
        assert_eq!(*watches.lock().unwrap(), 2, "deleted for a while");

        fs::remove_dir(&saves).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::create_dir(&saves).unwrap();
        reader.poll();
        reader.poll();
        assert_eq!(*watches.lock().unwrap(), 3, "replaced between two polls");
    }

    #[test]
    fn first_name_is_silent_then_changes_notify() {
        let dir = tempfile::tempdir().unwrap();
        let instance = MinecraftInstance::new(dir.path().to_owned());
        let (mut reader, queue) = scripted_reader();

        assert_eq!(kinds(&reader.on_active_instance_changed(&instance)), ["world", "modified"]);
        assert!(reader.on_active_instance_changed(&instance).is_empty(), "same instance again is a no-op");

        queue.lock().unwrap().push("World A".into());
        assert_eq!(kinds(&reader.poll()), ["modified"]);
        assert_eq!(reader.active_world().unwrap().name.as_deref(), Some("World A"));

        queue.lock().unwrap().push("World A".into());
        assert_eq!(kinds(&reader.poll()), ["modified"]);

        queue.lock().unwrap().push("World B".into());
        assert_eq!(kinds(&reader.poll()), ["world", "modified"]);
        assert_eq!(reader.active_world().unwrap().name.as_deref(), Some("World B"));
    }

    #[test]
    fn only_first_event_per_poll_and_end_detection() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("saves/W/DIM1/region")).unwrap();
        fs::create_dir_all(dir.path().join("saves/W/region")).unwrap();
        let instance = MinecraftInstance::new(dir.path().to_owned());
        let (mut reader, queue) = scripted_reader();
        reader.on_active_instance_changed(&instance);
        queue.lock().unwrap().extend(["W".to_owned(), "other".to_owned()]);
        reader.poll();
        let world = reader.active_world().unwrap();
        assert_eq!(world.name.as_deref(), Some("W"));
        assert!(world.has_entered_end);
    }

    #[test]
    fn ranked_instances_never_notify_modified() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("mods")).unwrap();
        fs::write(dir.path().join("mods/mcsrranked.jar"), "").unwrap();
        let instance = MinecraftInstance::new(dir.path().to_owned());
        let (mut reader, queue) = scripted_reader();
        assert_eq!(kinds(&reader.on_active_instance_changed(&instance)), ["world"]);
        queue.lock().unwrap().push("A".into());
        assert!(reader.poll().is_empty());
        queue.lock().unwrap().push("B".into());
        assert_eq!(kinds(&reader.poll()), ["world"]);
    }

    #[test]
    fn watcher_failure_keeps_going_without_events() {
        let dir = tempfile::tempdir().unwrap();
        let instance = MinecraftInstance::new(dir.path().to_owned());
        let mut reader = SavesReader::new(Box::new(|_| Err(io::Error::other("no"))));
        assert_eq!(kinds(&reader.on_active_instance_changed(&instance)), ["world", "modified"]);
        assert!(reader.poll().is_empty());
    }

    #[test]
    fn a_saves_folder_created_after_the_instance_was_found_is_still_watched() {
        let dir = tempfile::tempdir().unwrap();
        let instance = MinecraftInstance::new(dir.path().to_owned());
        let queue = Arc::new(Mutex::new(Vec::new()));
        let q = queue.clone();
        let mut reader = SavesReader::new(Box::new(move |saves: &Path| {
            if saves.is_dir() {
                Ok(Box::new(Scripted(q.clone())) as Box<dyn SavesWatcher>)
            } else {
                Err(io::Error::other("no saves folder"))
            }
        }));
        reader.on_active_instance_changed(&instance);
        assert!(reader.poll().is_empty());

        fs::create_dir(dir.path().join("saves")).unwrap();
        queue.lock().unwrap().push("New World".into());
        assert_eq!(kinds(&reader.poll()), ["modified"]);
        assert_eq!(reader.active_world().unwrap().name.as_deref(), Some("New World"));
    }

    #[test]
    fn real_filesystem_watcher_reports_world_folder() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        fs::create_dir_all(&saves).unwrap();
        let mut watcher = NotifyWatcher::new(&saves).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        fs::create_dir(saves.join("My World")).unwrap();
        let mut seen = Vec::new();
        for _ in 0..50 {
            seen.extend(watcher.drain());
            if seen.iter().any(|n| n == "My World") {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("no event for the world folder, saw {seen:?}");
    }
}
