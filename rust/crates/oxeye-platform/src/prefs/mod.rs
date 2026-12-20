//! Preferences persistence and the one-time import from Java's `java.util.prefs` store.

mod convert;
mod java_import;
mod store;

pub use convert::{apply_raw, ApplyReport};
pub use java_import::{
    parse_linux_prefs_xml, parse_macos_plist, parse_windows_reg_query, read_java_prefs, unescape_windows_name,
    JAVA_NODE,
};
pub use store::{PrefsStore, StoreError};
