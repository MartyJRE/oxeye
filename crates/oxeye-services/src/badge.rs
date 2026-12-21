//! The run-mode badge: "Verified-run mode" with the version and build commit, or "Practice". Every surface that shows
//! oxeye's output draws it (the main window, the OBS overlay image and the planned in-game overlay), so a verifier can
//! tell from a recording which mode was used, and a missing badge is itself suspicious.
//!
//! The badge ignores themes, translucency, the overlay's hide toggles and the language: its text, colours and size
//! are fixed here. A new output surface must draw [`RunModeBadge`] with [`RunModeBadge::colors`] and
//! [`BADGE_HEIGHT`], unconditionally.

use crate::theme::Rgba;

/// Height of the badge strip in pixels (points in the main window).
pub const BADGE_HEIGHT: i32 = 18;
/// Text size of the badge.
pub const BADGE_TEXT_SIZE: i32 = 12;

const VERIFIED_BACKGROUND: Rgba = Rgba::rgb(255, 212, 0);
const VERIFIED_TEXT: Rgba = Rgba::rgb(0, 0, 0);
const PRACTICE_BACKGROUND: Rgba = Rgba::rgb(40, 40, 40);
const PRACTICE_TEXT: Rgba = Rgba::rgb(200, 200, 200);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunModeBadge {
    pub verified: bool,
    /// The oxeye version, without a leading "v".
    pub version: String,
    /// The short commit the build was made from, or "dev".
    pub commit: String,
}

impl RunModeBadge {
    pub fn new(verified: bool, version: &str, commit: &str) -> Self {
        Self { verified, version: version.to_owned(), commit: commit.to_owned() }
    }

    /// Fixed English text, so that it reads the same to every verifier.
    pub fn text(&self) -> String {
        if self.verified {
            format!("Verified-run mode \u{b7} oxeye v{} \u{b7} {}", self.version, self.commit)
        } else {
            "Practice".to_owned()
        }
    }

    /// Background and text colour.
    pub fn colors(&self) -> (Rgba, Rgba) {
        if self.verified {
            (VERIFIED_BACKGROUND, VERIFIED_TEXT)
        } else {
            (PRACTICE_BACKGROUND, PRACTICE_TEXT)
        }
    }

    /// The verified badge is bold; "Practice" is a small, plain label.
    pub fn bold(&self) -> bool {
        self.verified
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_verified_badge_names_the_mode_version_and_commit() {
        let badge = RunModeBadge::new(true, "0.1.0", "abc1234");
        assert_eq!(badge.text(), "Verified-run mode \u{b7} oxeye v0.1.0 \u{b7} abc1234");
        assert_eq!(RunModeBadge::new(false, "0.1.0", "abc1234").text(), "Practice");
    }

    #[test]
    fn the_verified_badge_is_high_contrast() {
        let (bg, fg) = RunModeBadge::new(true, "0", "dev").colors();
        let luminance = |c: Rgba| 0.2126 * f64::from(c.r) + 0.7152 * f64::from(c.g) + 0.0722 * f64::from(c.b);
        assert!(luminance(bg) - luminance(fg) > 180.0);
        assert_eq!((bg.a, fg.a), (255, 255), "opaque");
    }
}
