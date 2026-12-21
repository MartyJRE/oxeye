use std::path::{Path, PathBuf};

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
}
