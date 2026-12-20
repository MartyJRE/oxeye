//! Secondary windows. Settings and notifications are placeholders until their ports land; the about window carries
//! the attribution and licence notice.

use eframe::egui::{self, Context, ViewportBuilder, ViewportClass, ViewportId};
use nbb_services::update_checker::VersionUrl;

use crate::view::VERSION;

pub const UPSTREAM_URL: &str = "https://github.com/Ninjabrain1/Ninjabrain-Bot";
pub const ATTRIBUTION: &str = "Rust port of Ninjabrain Bot by Ninjabrain1";
pub const LICENSE_NOTICE: &str =
    "This program is free software: you can redistribute it and/or modify it under the terms of \
the GNU General Public License version 3 as published by the Free Software Foundation. It is distributed without any \
warranty, see the LICENSE file for details.";

#[derive(Default)]
pub struct ChildWindows {
    pub settings: bool,
    pub notifications: bool,
    pub about: bool,
}

impl ChildWindows {
    /// Entry point for the options window.
    pub fn open_settings(&mut self) {
        self.settings = !self.settings;
    }

    /// Entry point for the notifications window.
    pub fn open_notifications(&mut self) {
        self.notifications = !self.notifications;
    }

    pub fn open_about(&mut self) {
        self.about = true;
    }

    pub fn show(&mut self, ctx: &Context, update: Option<&VersionUrl>) {
        if self.about {
            show_window(ctx, "about", "About", [380.0, 230.0], &mut self.about, |ui| {
                ui.heading(format!("Ninjabrain Bot v{VERSION}"));
                ui.hyperlink_to(ATTRIBUTION, UPSTREAM_URL);
                ui.add_space(8.0);
                ui.label(LICENSE_NOTICE);
                ui.add_space(8.0);
                ui.hyperlink_to("GNU GPL v3.0", "https://www.gnu.org/licenses/gpl-3.0.html");
            });
        }
        if self.settings {
            show_window(ctx, "settings", "Settings", [360.0, 160.0], &mut self.settings, |ui| {
                ui.label("The settings window is not ported yet.");
            });
        }
        if self.notifications {
            show_window(ctx, "notifications", "Notifications", [360.0, 160.0], &mut self.notifications, |ui| {
                match update {
                    Some(update) => {
                        ui.label(format!("A new version is available: {}", update.tag));
                        ui.hyperlink_to("Download", &update.html_url);
                    }
                    None => {
                        ui.label("No notifications.");
                    }
                }
            });
        }
    }
}

fn show_window(
    ctx: &Context,
    id: &str,
    title: &str,
    size: [f32; 2],
    open: &mut bool,
    mut content: impl FnMut(&mut egui::Ui),
) {
    let builder = ViewportBuilder::default().with_title(title).with_inner_size(size).with_always_on_top();
    ctx.show_viewport_immediate(ViewportId::from_hash_of(id), builder, |ui, class| {
        if class == ViewportClass::EmbeddedWindow {
            return;
        }
        egui::Frame::central_panel(ui.style()).show(ui, |ui| content(ui));
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            *open = false;
        }
    });
}
