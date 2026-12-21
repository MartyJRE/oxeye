use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use oxeye_core::version::McVersion;

use super::options::{read_options, Options};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinecraftInstance {
    pub minecraft_dir: PathBuf,
    pub saves_dir: PathBuf,
    /// MCSR Ranked disables world-modified notifications (the mod handles resets itself).
    pub is_ranked: bool,
    pub mc_version: Option<McVersion>,
}

impl MinecraftInstance {
    pub fn new(minecraft_dir: PathBuf) -> Self {
        let is_ranked = has_ranked_mod(&minecraft_dir);
        Self { saves_dir: minecraft_dir.join("saves"), minecraft_dir, is_ranked, mc_version: None }
    }

    pub fn options_path(&self) -> PathBuf {
        self.minecraft_dir.join("options.txt")
    }

    /// Reads `options.txt` fresh each call, since the user can change settings while the bot runs.
    pub fn read_options(&self) -> Option<Options> {
        read_options(&self.options_path())
    }
}

fn has_ranked_mod(minecraft_dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(minecraft_dir.join("mods")) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        name.contains("mcsrranked") && name.ends_with(".jar")
    })
}

/// Pre-generated worlds (such as MCSR Ranked's) have their End region files written within this long after the world
/// folder was created, before the player does anything.
pub const PREGENERATION_WINDOW: Duration = Duration::from_secs(120);

/// A pre-generated End covers at most the four regions around the origin; more means the player went further out.
const PREGENERATED_END_REGION_FILES: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldFile {
    pub instance: MinecraftInstance,
    /// `None` until the first save-folder modification tells us which world is open.
    pub name: Option<String>,
    pub has_entered_end: bool,
}

impl WorldFile {
    pub fn new(instance: MinecraftInstance, name: Option<String>) -> Self {
        Self { instance, name, has_entered_end: false }
    }

    pub fn path(&self) -> Option<PathBuf> {
        self.name.as_ref().map(|name| self.instance.saves_dir.join(name))
    }

    /// The new layout (`dimensions/minecraft`, 26.1+) wins over the legacy one (`region`) when both exist.
    pub fn end_region_dir(&self) -> Option<PathBuf> {
        let world = self.path()?;
        let mut result = None;
        if world.join("region").exists() {
            result = Some(world.join("DIM1").join("region"));
        }
        if world.join("dimensions").join("minecraft").exists() {
            result = Some(world.join("dimensions").join("minecraft").join("the_end").join("region"));
        }
        result
    }
}

impl WorldFile {
    /// Whether the player has been in the End, judged from the End's region folder.
    ///
    /// The folder existing is not enough: a pre-generated world already has region files for the End spawn
    /// (upstream #71, #194). Those files were written right after the world folder was created and number at
    /// most four, so such a world only counts once a file changed later or more regions exist. Where the
    /// filesystem doesn't report creation times, an existing folder counts, as it always did.
    pub fn end_has_been_entered(&self) -> bool {
        let Some(dir) = self.end_region_dir() else { return false };
        if !dir.exists() {
            return false;
        }
        let files = region_file_times(&dir);
        if files.len() > PREGENERATED_END_REGION_FILES {
            return true;
        }
        let created = self.path().and_then(|world| world.metadata().ok()).and_then(|meta| meta.created().ok());
        let (Some(created), false) = (created, files.is_empty()) else { return true };
        files.iter().any(|modified| modified.duration_since(created).is_ok_and(|age| age > PREGENERATION_WINDOW))
    }
}

fn region_file_times(dir: &Path) -> Vec<SystemTime> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "mca"))
        .filter_map(|entry| entry.metadata().ok()?.modified().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn ranked_detection() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!MinecraftInstance::new(dir.path().to_owned()).is_ranked);
        fs::create_dir(dir.path().join("mods")).unwrap();
        fs::write(dir.path().join("mods/mcsrranked-1.0.txt"), "").unwrap();
        assert!(!MinecraftInstance::new(dir.path().to_owned()).is_ranked);
        fs::write(dir.path().join("mods/mcsrranked-1.0.jar"), "").unwrap();
        assert!(MinecraftInstance::new(dir.path().to_owned()).is_ranked);
    }

    #[test]
    fn end_region_layouts() {
        let dir = tempfile::tempdir().unwrap();
        let instance = MinecraftInstance::new(dir.path().to_owned());
        let mut world = WorldFile::new(instance.clone(), None);
        assert_eq!(world.end_region_dir(), None);
        world.name = Some("w".into());
        assert_eq!(world.end_region_dir(), None);
        fs::create_dir_all(dir.path().join("saves/w/region")).unwrap();
        assert_eq!(world.end_region_dir(), Some(dir.path().join("saves/w/DIM1/region")));
        fs::create_dir_all(dir.path().join("saves/w/dimensions/minecraft")).unwrap();
        assert_eq!(world.end_region_dir(), Some(dir.path().join("saves/w/dimensions/minecraft/the_end/region")));
    }

    fn world_with_end_files(
        names: &[&str],
        modified_after_creation: Option<Duration>,
    ) -> (tempfile::TempDir, WorldFile) {
        let dir = tempfile::tempdir().unwrap();
        let region = dir.path().join("saves/w/DIM1/region");
        fs::create_dir_all(&region).unwrap();
        fs::create_dir_all(dir.path().join("saves/w/region")).unwrap();
        for name in names {
            let file = fs::File::create(region.join(name)).unwrap();
            if let Some(after) = modified_after_creation {
                file.set_modified(SystemTime::now() + after).unwrap();
            }
        }
        let world = WorldFile::new(MinecraftInstance::new(dir.path().to_owned()), Some("w".into()));
        (dir, world)
    }

    const SPAWN_REGIONS: [&str; 4] = ["r.-1.-1.mca", "r.-1.0.mca", "r.0.-1.mca", "r.0.0.mca"];

    #[test]
    fn a_pregenerated_end_is_not_entered() {
        let (_dir, world) = world_with_end_files(&SPAWN_REGIONS, None);
        assert!(!world.end_has_been_entered());
    }

    #[test]
    fn spawn_regions_written_long_after_the_world_was_created_mean_the_end_was_entered() {
        let (_dir, world) = world_with_end_files(&["r.0.0.mca"], Some(PREGENERATION_WINDOW * 3));
        assert!(world.end_has_been_entered());
    }

    #[test]
    fn more_than_the_four_spawn_regions_mean_the_player_went_out_there() {
        let (_dir, world) = world_with_end_files(&[&SPAWN_REGIONS[..], &["r.1.0.mca"]].concat(), None);
        assert!(world.end_has_been_entered());
    }

    #[test]
    fn a_missing_end_folder_or_a_missing_world_is_not_entered() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("saves/w/region")).unwrap();
        let instance = MinecraftInstance::new(dir.path().to_owned());
        assert!(!WorldFile::new(instance.clone(), Some("w".into())).end_has_been_entered());
        assert!(!WorldFile::new(instance, None).end_has_been_entered());
    }

    #[test]
    fn the_new_dimension_layout_is_judged_the_same_way() {
        let dir = tempfile::tempdir().unwrap();
        let region = dir.path().join("saves/w/dimensions/minecraft/the_end/region");
        fs::create_dir_all(&region).unwrap();
        for name in SPAWN_REGIONS {
            fs::File::create(region.join(name)).unwrap();
        }
        let world = WorldFile::new(MinecraftInstance::new(dir.path().to_owned()), Some("w".into()));
        assert!(!world.end_has_been_entered());
        let file = fs::File::options().write(true).open(region.join("r.0.0.mca")).unwrap();
        file.set_modified(SystemTime::now() + PREGENERATION_WINDOW * 2).unwrap();
        assert!(world.end_has_been_entered());
    }
}
