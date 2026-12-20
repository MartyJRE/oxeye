use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::de::DeserializeOwned;
use serde::Serialize;

use super::{apply_raw, read_java_prefs};
use crate::fsutil::write_atomic;

#[derive(Debug)]
pub enum StoreError {
    Io(io::Error),
    Parse(serde_json::Error),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::Io(e) => write!(f, "preferences io error: {e}"),
            StoreError::Parse(e) => write!(f, "preferences file is not valid: {e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<io::Error> for StoreError {
    fn from(e: io::Error) -> Self {
        StoreError::Io(e)
    }
}

/// A JSON preferences file, by default `<config dir>/preferences.json`.
#[derive(Debug, Clone)]
pub struct PrefsStore {
    path: PathBuf,
}

impl PrefsStore {
    pub fn default_path() -> Option<PathBuf> {
        ProjectDirs::from("", "", "NinjabrainBot").map(|dirs| dirs.config_dir().join("preferences.json"))
    }

    pub fn in_config_dir() -> Option<Self> {
        Self::default_path().map(Self::at)
    }

    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn exists(&self) -> bool {
        self.path.exists()
    }

    /// A missing file yields `T::default()`. Use `#[serde(default)]` on the struct so older files keep loading.
    pub fn load<T: DeserializeOwned + Default>(&self) -> Result<T, StoreError> {
        match fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(StoreError::Parse),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save<T: Serialize>(&self, value: &T) -> Result<(), StoreError> {
        let bytes = serde_json::to_vec_pretty(value).map_err(StoreError::Parse)?;
        write_atomic(&self.path, &bytes)?;
        Ok(())
    }

    /// First-run behaviour: if the file does not exist yet, import the Java store (read-only), write the result
    /// and return it. After that the Java store is never consulted again, because the file now exists.
    pub fn load_or_import_java<T: Serialize + DeserializeOwned + Default>(&self) -> Result<T, StoreError> {
        if self.exists() {
            return self.load();
        }
        let raw = read_java_prefs().unwrap_or_default();
        let value = if raw.is_empty() { T::default() } else { apply_raw::<T>(&raw).0 };
        self.save(&value)?;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct P {
        a: i32,
        name: Option<String>,
    }

    #[test]
    fn missing_file_gives_default_then_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let store = PrefsStore::at(dir.path().join("x/preferences.json"));
        assert_eq!(store.load::<P>().unwrap(), P::default());
        let p = P { a: 3, name: Some("n".into()) };
        store.save(&p).unwrap();
        assert_eq!(store.load::<P>().unwrap(), p);
    }

    #[test]
    fn missing_fields_use_defaults_and_garbage_errors() {
        let dir = tempfile::tempdir().unwrap();
        let store = PrefsStore::at(dir.path().join("p.json"));
        fs::write(store.path(), r#"{"a": 7}"#).unwrap();
        assert_eq!(store.load::<P>().unwrap(), P { a: 7, name: None });
        fs::write(store.path(), "garbage").unwrap();
        assert!(matches!(store.load::<P>(), Err(StoreError::Parse(_))));
    }
}
