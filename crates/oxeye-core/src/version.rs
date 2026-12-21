use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum McVersion {
    #[serde(rename = "PRE_119")]
    Pre119,
    #[serde(rename = "POST_119")]
    Post119,
}

impl McVersion {
    pub fn from_version_string(version: &str) -> Option<McVersion> {
        let mut parts = version.split('.');
        let major: i32 = parts.next()?.parse().ok()?;
        let second = parts.next()?;
        if major < 26 && major != 1 {
            return None;
        }
        let minor = if major != 1 { major } else { second.parse().ok()? };
        Some(if minor < 19 { McVersion::Pre119 } else { McVersion::Post119 })
    }

    /// Block offset of the stronghold start piece within its chunk.
    pub fn stronghold_chunk_coord(self) -> i32 {
        match self {
            McVersion::Pre119 => 8,
            McVersion::Post119 => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_version_strings() {
        assert_eq!(McVersion::from_version_string("1.16.1"), Some(McVersion::Pre119));
        assert_eq!(McVersion::from_version_string("1.19"), Some(McVersion::Post119));
        assert_eq!(McVersion::from_version_string("26.1"), Some(McVersion::Post119));
        assert_eq!(McVersion::from_version_string("25.1"), None);
        assert_eq!(McVersion::from_version_string("1"), None);
        assert_eq!(McVersion::from_version_string(""), None);
        assert_eq!(McVersion::from_version_string("1.x"), None);
    }

    #[test]
    fn year_based_versions_are_post_119() {
        for version in ["26.1", "26.1.1", "26.1.2", "26.2", "26.10", "27.1"] {
            assert_eq!(McVersion::from_version_string(version), Some(McVersion::Post119), "{version}");
        }
        assert_eq!(McVersion::from_version_string("1.21.4"), Some(McVersion::Post119));
        assert_eq!(McVersion::from_version_string("1.18.2"), Some(McVersion::Pre119));
        assert_eq!(McVersion::from_version_string("1.8.9"), Some(McVersion::Pre119));
    }
}
