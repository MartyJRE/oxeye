use std::fs;
use std::io;
use std::path::PathBuf;

use tiny_skia::Pixmap;

use super::{overlay_path, OverlayView, Renderer};

/// `IImageWriter`.
pub trait ImageWriter {
    fn write(&mut self, image: &Pixmap);
    fn delete(&mut self);
}

/// `NinjabrainBotOverlayImageWriter`: PNG at [`overlay_path`].
pub struct PngFileWriter {
    path: PathBuf,
}

impl PngFileWriter {
    pub fn new() -> Self {
        Self { path: overlay_path() }
    }

    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    fn try_write(&self, image: &Pixmap) -> io::Result<()> {
        let png = image.encode_png().map_err(|e| io::Error::other(e.to_string()))?;
        fs::write(&self.path, png)
    }
}

impl Default for PngFileWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageWriter for PngFileWriter {
    fn write(&mut self, image: &Pixmap) {
        if let Err(e) = self.try_write(image) {
            log::warn!("Failed to write OBS overlay image: {e}");
        }
    }

    fn delete(&mut self) {
        if fs::remove_file(&self.path).is_err() {
            log::warn!("Warning: Failed to delete OBS overlay image.");
        }
    }
}

/// The preferences `OBSOverlay` reads.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlaySettings {
    /// `use_obs_overlay`.
    pub enabled: bool,
    /// `overlay_auto_hide`.
    pub auto_hide: bool,
    /// `overlay_hide_delay`, seconds.
    pub hide_delay_secs: f32,
    /// `overlay_lock_hide`.
    pub hide_when_locked: bool,
    /// Show a blank image while there is nothing to display (Java always did).
    pub hide_when_idle: bool,
    /// Java passes 100 ms.
    pub min_update_delay_ms: u64,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_hide: false,
            hide_delay_secs: 30.0,
            hide_when_locked: false,
            hide_when_idle: true,
            min_update_delay_ms: 100,
        }
    }
}

/// `OBSOverlay` without Swing timers: the app reports changes with [`mark_changed`](Self::mark_changed) and calls
/// [`tick`](Self::tick) regularly (every ~10 ms is plenty) with a monotonic millisecond clock. The view is
/// only built when something is actually drawn.
pub struct OverlayController<W: ImageWriter> {
    writer: W,
    renderer: Renderer,
    settings: OverlaySettings,
    last_update_ms: i64,
    draw_at_ms: Option<u64>,
    clear_at_ms: Option<u64>,
}

impl<W: ImageWriter> OverlayController<W> {
    /// Like `new OBSOverlay(...)`, including its initial `markShouldUpdate`.
    pub fn new(
        writer: W,
        renderer: Renderer,
        settings: OverlaySettings,
        now_ms: u64,
        view: &mut dyn FnMut() -> OverlayView,
    ) -> Self {
        let mut controller = Self {
            writer,
            renderer,
            last_update_ms: now_ms as i64 - settings.min_update_delay_ms as i64,
            settings,
            draw_at_ms: None,
            clear_at_ms: None,
        };
        controller.mark_changed(now_ms, view);
        controller
    }

    pub fn settings(&self) -> &OverlaySettings {
        &self.settings
    }

    /// Switches the language of the rendered image.
    pub fn set_renderer(&mut self, renderer: Renderer) {
        self.renderer = renderer;
    }

    /// The domain model or any display-affecting setting changed.
    pub fn mark_changed(&mut self, now_ms: u64, view: &mut dyn FnMut() -> OverlayView) {
        let since_last = now_ms as i64 - self.last_update_ms;
        let min_delay = self.settings.min_update_delay_ms as i64;
        if since_last < min_delay - 10 {
            // `drawLater`: restart the single update timer
            self.draw_at_ms = Some(now_ms + (10 + min_delay - since_last) as u64);
            return;
        }
        self.draw_and_write(now_ms, view);
        self.last_update_ms = now_ms as i64;
    }

    /// Replaces the settings. Turning the overlay on redraws, turning it off deletes the file; a changed hide
    /// delay or auto-hide flag redraws like any other display setting.
    pub fn set_settings(&mut self, settings: OverlaySettings, now_ms: u64, view: &mut dyn FnMut() -> OverlayView) {
        let was_enabled = self.settings.enabled;
        let display_changed = self.settings.hide_delay_secs != settings.hide_delay_secs
            || self.settings.auto_hide != settings.auto_hide
            || self.settings.hide_when_locked != settings.hide_when_locked
            || self.settings.hide_when_idle != settings.hide_when_idle;
        self.settings = settings;
        if self.settings.enabled != was_enabled {
            if self.settings.enabled {
                self.mark_changed(now_ms, view);
            } else {
                self.writer.delete();
            }
        } else if display_changed {
            self.mark_changed(now_ms, view);
        }
    }

    /// Fires due timers.
    pub fn tick(&mut self, now_ms: u64, view: &mut dyn FnMut() -> OverlayView) {
        if self.clear_at_ms.is_some_and(|at| now_ms >= at) {
            self.clear(now_ms, view);
        }
        if self.draw_at_ms.is_some_and(|at| now_ms >= at) {
            self.draw_at_ms = None;
            self.mark_changed(now_ms, view);
        }
    }

    fn clear(&mut self, now_ms: u64, view: &mut dyn FnMut() -> OverlayView) {
        if !self.settings.enabled {
            return;
        }
        self.writer.write(&self.renderer.blank(&view()));
        if self.settings.auto_hide {
            self.clear_at_ms = None;
        } else {
            // Swing timers repeat until stopped
            self.clear_at_ms = Some(now_ms + self.hide_delay_ms());
        }
    }

    fn hide_delay_ms(&self) -> u64 {
        (self.settings.hide_delay_secs * 1000.0) as u64
    }

    fn draw_and_write(&mut self, now_ms: u64, view: &mut dyn FnMut() -> OverlayView) {
        if !self.settings.enabled {
            return;
        }
        let view = view();
        let hide_because_locked = self.settings.hide_when_locked && view.locked;
        let hide_because_idle = self.settings.hide_when_idle && view.is_idle();
        if !hide_because_idle && !hide_because_locked {
            let image = self.renderer.render(&view);
            self.reset_clear_timer(now_ms);
            self.writer.write(&image);
        } else {
            self.writer.write(&self.renderer.blank(&view));
        }
    }

    fn reset_clear_timer(&mut self, now_ms: u64) {
        self.clear_at_ms = self.settings.auto_hide.then(|| now_ms + self.hide_delay_ms());
    }

    /// `OBSOverlay.dispose`: leaves a transparent image behind.
    pub fn dispose(mut self, now_ms: u64, view: &mut dyn FnMut() -> OverlayView) -> W {
        self.clear(now_ms, view);
        self.writer
    }
}
