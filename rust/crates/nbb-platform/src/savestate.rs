//! Port of `io/savestate`. The Java side wrote the serialized domain model to a file in the temp directory;
//! here the payload is any serde type, stored as JSON in the same place.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::fsutil::write_atomic;

pub const DEFAULT_FILE_NAME: &str = "NinjabrainBot-save-state.json";

#[derive(Debug, Clone)]
pub struct SaveStateFile {
    path: PathBuf,
}

impl SaveStateFile {
    /// The default location: `NinjabrainBot-save-state.json` in the OS temp directory (like `TempFileAccessor`).
    pub fn in_temp_dir() -> Self {
        Self::at(std::env::temp_dir().join(DEFAULT_FILE_NAME))
    }

    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn save<T: Serialize>(&self, state: &T) -> io::Result<()> {
        let bytes = serde_json::to_vec(state).map_err(io::Error::other)?;
        write_atomic(&self.path, &bytes)
    }

    /// `Ok(None)` when no state was saved. A file that can't be parsed is deleted and reported as `Err`,
    /// so a corrupt state is never retried (as in `DomainModelImportExportService`).
    pub fn load<T: DeserializeOwned>(&self) -> io::Result<Option<T>> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        match serde_json::from_slice(&bytes) {
            Ok(state) => Ok(Some(state)),
            Err(e) => {
                self.delete();
                Err(io::Error::new(io::ErrorKind::InvalidData, e))
            }
        }
    }

    pub fn delete(&self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct State {
        throws: Vec<(f64, f64)>,
        name: String,
    }

    #[test]
    fn round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let file = SaveStateFile::at(dir.path().join("sub/state.json"));
        assert_eq!(file.load::<State>().unwrap(), None);
        let state = State { throws: vec![(1.5, -2.0)], name: "a".into() };
        file.save(&state).unwrap();
        assert_eq!(file.load::<State>().unwrap(), Some(state));
    }

    #[test]
    fn corrupt_file_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let file = SaveStateFile::at(dir.path().join("state.json"));
        fs::write(file.path(), "{nope").unwrap();
        assert!(file.load::<State>().is_err());
        assert!(!file.path().exists());
        assert_eq!(file.load::<State>().unwrap(), None);
    }

    #[test]
    fn overwrite_leaves_no_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = SaveStateFile::at(dir.path().join("state.json"));
        file.save(&1).unwrap();
        file.save(&2).unwrap();
        assert_eq!(file.load::<i32>().unwrap(), Some(2));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
