//! Port of `io/overlay/`: the OBS overlay.
//!
//! Java renders the whole main window (`NinjabrainBotFrame.paint`) into an ARGB image and writes it to
//! `<tmpdir>/nb-overlay.png`, which OBS shows as an image source. The image is fully transparent while the
//! app has nothing to show (idle), the calculator is locked with "hide when locked" on, or the auto-hide
//! delay has run out. Writes are throttled to one per `min_update_delay` and happen on model/setting changes.

mod controller;
mod render;
mod text;
mod view;

pub use controller::{ImageWriter, OverlayController, OverlaySettings, PngFileWriter};
pub use render::{Renderer, ZOOMED_MARKER};
pub use text::Span;
pub use view::*;

pub const OVERLAY_FILE_NAME: &str = "nb-overlay.png";

/// `System.getProperty("java.io.tmpdir")/nb-overlay.png`.
pub fn overlay_path() -> std::path::PathBuf {
    std::env::temp_dir().join(OVERLAY_FILE_NAME)
}

#[cfg(test)]
mod tests;
