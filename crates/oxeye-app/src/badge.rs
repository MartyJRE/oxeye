//! Draws the run-mode badge ([`RunModeBadge`]) with egui. The main window uses it, and the in-game overlay must too:
//! call [`paint_badge`] with a painter that has no opacity applied, after everything else, on every frame.

use eframe::egui::{Align2, CornerRadius, FontId, Painter, Rect};
use oxeye_services::badge::{RunModeBadge, BADGE_HEIGHT, BADGE_TEXT_SIZE};

use crate::ui::color;

pub const BADGE_HEIGHT_POINTS: f32 = BADGE_HEIGHT as f32;

/// Fills `rect` with the badge. `painter` must be fully opaque: the translucent window setting does not apply.
pub fn paint_badge(painter: &Painter, rect: Rect, badge: &RunModeBadge, corners: CornerRadius) {
    let (background, text) = badge.colors();
    painter.rect_filled(rect, corners, color(background));
    let font = FontId::proportional(BADGE_TEXT_SIZE as f32);
    let label = badge.text();
    painter.text(rect.center(), Align2::CENTER_CENTER, &label, font.clone(), color(text));
    if badge.bold() {
        let offset = eframe::egui::vec2(0.6, 0.0);
        painter.text(rect.center() + offset, Align2::CENTER_CENTER, &label, font, color(text));
    }
}
