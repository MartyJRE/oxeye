//! Draws the main window as Swing lays it out (`NinjabrainBotFrame` and its panels), from an [`OverlayView`].
//! Same structure, texts, colours and sizes; glyph shapes and anti-aliasing differ from Java2D.

use tiny_skia::Pixmap;

use super::text::{Align, Fonts, Span, TextStyle};
use super::view::*;
use crate::assets::{EXIT_ICON, INFO_ICON, LOCK_ICON, MINIMIZE_ICON, SETTINGS_ICON, WARNING_ICON};
use crate::badge::{BADGE_HEIGHT, BADGE_TEXT_SIZE};
use crate::i18n::{Arg, I18n};
use crate::theme::{ColorMap, Rgba, Theme};

const NUM_DETAILED_ROWS: usize = 5;
const BUTTON_PANEL_HEIGHT: i32 = 24;
const COORDS_PLACEHOLDER: &str = "\u{1}";
const MIN_VISIBLE_THROWS: usize = 3;
/// Marks a throw measured in a tall game view, which uses the zoomed σ.
pub const ZOOMED_MARKER: &str = "Z";

pub struct Renderer {
    i18n: I18n,
    fonts: Fonts,
    icons: Icons,
}

struct Icons {
    lock: Pixmap,
    info: Pixmap,
    warning: Pixmap,
    exit: Pixmap,
    minimize: Pixmap,
    settings: Pixmap,
}

fn decode(bytes: &[u8]) -> Pixmap {
    Pixmap::decode_png(bytes).expect("bundled icon is a valid PNG")
}

impl Renderer {
    pub fn new(i18n: I18n) -> Self {
        Self {
            i18n,
            fonts: Fonts::bundled(),
            icons: Icons {
                lock: decode(LOCK_ICON),
                info: decode(INFO_ICON),
                warning: decode(WARNING_ICON),
                exit: decode(EXIT_ICON),
                minimize: decode(MINIMIZE_ICON),
                settings: decode(SETTINGS_ICON),
            },
        }
    }

    /// Use a system font for glyphs Open Sans lacks (needed for CJK languages).
    pub fn with_fallback_font(mut self, font_data: Vec<u8>) -> Result<Self, ab_glyph::InvalidFont> {
        self.fonts = self.fonts.with_fallback(font_data)?;
        Ok(self)
    }

    fn text(&self, key: &str, args: &[Arg]) -> String {
        self.i18n.get(key, args).unwrap_or_else(|_| key.to_owned())
    }

    /// The window size: width by preferred height, as `NinjabrainBotFrame.updateSize` computes it.
    pub fn frame_size(&self, view: &OverlayView) -> (u32, u32) {
        let layout = Layout::new(self, view);
        (layout.width as u32, layout.total_height as u32)
    }

    /// The image size: the window with the run-mode badge below it.
    pub fn image_size(&self, view: &OverlayView) -> (u32, u32) {
        let (w, h) = self.frame_size(view);
        (w, h + BADGE_HEIGHT as u32)
    }

    /// What Java writes while idle, locked or timed out: a fully transparent window. The badge stays.
    pub fn blank(&self, view: &OverlayView) -> Pixmap {
        let mut painter = self.painter(view);
        painter.paint_badge();
        painter.pixmap
    }

    /// Paints the window and the badge.
    pub fn render(&self, view: &OverlayView) -> Pixmap {
        let mut painter = self.painter(view);
        painter.paint();
        painter.paint_badge();
        painter.pixmap
    }

    fn painter<'a>(&'a self, view: &'a OverlayView) -> Painter<'a> {
        let layout = Layout::new(self, view);
        let (w, h) = self.image_size(view);
        Painter {
            r: self,
            view,
            theme: &view.theme,
            sz: view.options.size.preference(),
            map: view.theme.certainty_color_map(),
            pixmap: Pixmap::new(w.max(1), h.max(1)).expect("non-zero size"),
            layout,
        }
    }
}

/// Heights of the stacked panels.
struct Layout {
    width: i32,
    title_bar: i32,
    main: i32,
    messages: Vec<i32>,
    throws_header: i32,
    throw_row: i32,
    throw_rows: usize,
    total_height: i32,
}

impl Layout {
    fn new(r: &Renderer, view: &OverlayView) -> Self {
        let o = &view.options;
        let sz = o.size.preference();
        let extra = if o.show_angle_updates && o.detailed { sz.angle_column_width } else { 0 };
        let width = sz.width + extra;
        let title_bar = sz.text_size_title_large + sz.padding_title * 2 + 1;
        let row = sz.padding + sz.text_size_medium;
        let main = match &view.main {
            MainContent::AllAdvancements(rows) => (rows.len() as i32 + 1) * (sz.text_size_medium + sz.padding_thin * 2),
            _ if !o.detailed => {
                let labels = if o.show_angle_updates { 4 } else { 3 };
                labels * row + (labels - 1) * sz.padding_thin
            }
            _ => (1 + NUM_DETAILED_ROWS as i32) * row,
        };
        let messages: Vec<i32> = view.messages.iter().map(|m| message_height(r, &sz, width, m)).collect();
        let throw_row = sz.text_size_small + sz.padding_thin * 2;
        let divine = i32::from(view.divine_fossil.is_some());
        let throw_rows = (MIN_VISIBLE_THROWS - divine as usize).max(view.throws.len());
        let total_height = title_bar
            + main
            + messages.iter().sum::<i32>()
            + BUTTON_PANEL_HEIGHT
            + throw_row * (1 + divine + throw_rows as i32);
        Self { width, title_bar, main, messages, throws_header: throw_row, throw_row, throw_rows, total_height }
    }
}

const MESSAGE_ICON_MARGIN_X: i32 = 6;
const MESSAGE_ICON_MARGIN_Y: i32 = 4;
const MESSAGE_ICON_SIZE: i32 = 16;

fn message_height(r: &Renderer, sz: &SizePreference, width: i32, message: &InformationMessage) -> i32 {
    let text_width = width - MESSAGE_ICON_SIZE - 2 * MESSAGE_ICON_MARGIN_X;
    let lines = wrap(&r.fonts, &message.message, sz.text_size_small, text_width).len() as i32;
    let text_height = lines * r.fonts.line_height(sz.text_size_small);
    // one pixel for the bottom border
    text_height.max(MESSAGE_ICON_SIZE + 2 * MESSAGE_ICON_MARGIN_Y) + 1
}

fn wrap(fonts: &Fonts, text: &str, size: i32, max_width: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() { word.to_owned() } else { format!("{current} {word}") };
        if !current.is_empty() && fonts.width(&candidate, size) > max_width as f32 {
            lines.push(std::mem::take(&mut current));
            current = word.to_owned();
        } else {
            current = candidate;
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

/// The largest text size up to `size` whose width fits, but not below 55%, where text becomes unreadable.
fn fitting_size(size: i32, max_width: f32, width_at: impl Fn(i32) -> f32) -> i32 {
    let smallest = (size * 55 + 99) / 100;
    (smallest..=size).rev().find(|s| width_at(*s) <= max_width).unwrap_or(smallest)
}

struct Painter<'a> {
    r: &'a Renderer,
    view: &'a OverlayView,
    theme: &'a Theme,
    sz: SizePreference,
    map: ColorMap,
    pixmap: Pixmap,
    layout: Layout,
}

impl Painter<'_> {
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgba) {
        let (pw, ph) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        for yy in y.max(0)..(y + h).min(ph) {
            for xx in x.max(0)..(x + w).min(pw) {
                super::text::blend(&mut self.pixmap, xx, yy, color, 1.0);
            }
        }
    }

    fn style(&self, size: i32, bold: bool, color: Rgba) -> TextStyle {
        TextStyle { size, bold, color }
    }

    fn spans_width(&self, spans: &[Span], style: TextStyle) -> f32 {
        spans.iter().map(|s| self.r.fonts.width(&s.text, style.size)).sum()
    }

    /// Text that does not even fit at the smallest size is shortened, as Swing does with every text that does not fit.
    fn clip(&self, spans: &[Span], style: TextStyle, width: i32) -> Vec<Span> {
        if self.spans_width(spans, style) <= width as f32 {
            return spans.to_vec();
        }
        let ellipsis = "...";
        let ellipsis_width = self.r.fonts.width(ellipsis, style.size);
        let mut kept = spans.to_vec();
        while let Some(last) = kept.last_mut() {
            if last.text.pop().is_none() {
                kept.pop();
                continue;
            }
            if self.spans_width(&kept, style) + ellipsis_width <= width as f32 {
                break;
            }
        }
        let color = kept.last().map_or(style.color, |s| s.color);
        kept.push(Span::new(ellipsis, color));
        kept
    }

    /// Draws coloured runs inside `x..x + w`, vertically centred in `y..y + h`.
    fn spans(&mut self, spans: &[Span], style: TextStyle, rect: (i32, i32, i32, i32), align: Align) {
        let (x, y, w, h) = rect;
        let size = fitting_size(style.size, w as f32, |size| self.spans_width(spans, TextStyle { size, ..style }));
        let style = TextStyle { size, ..style };
        let clipped = self.clip(spans, style, w);
        let spans = clipped.as_slice();
        let total = self.spans_width(spans, style);
        let mut cursor = match align {
            Align::Left => x as f32,
            Align::Center => x as f32 + (w as f32 - total) / 2.0,
            Align::Right => x as f32 + w as f32 - total,
        };
        for span in spans {
            let st = TextStyle { color: span.color, ..style };
            cursor += self.r.fonts.draw(&mut self.pixmap, &span.text, st, cursor, y, h);
        }
    }

    fn label(&mut self, text: &str, style: TextStyle, rect: (i32, i32, i32, i32), align: Align) {
        self.spans(&[Span::new(text, style.color)], style, rect, align);
    }

    fn icon(&mut self, which: fn(&Icons) -> &Pixmap, tint: Rgba, rect: (i32, i32, i32, i32)) {
        let source = which(&self.r.icons);
        let mut tinted = Pixmap::new(source.width(), source.height()).expect("icon size");
        for (dst, src) in tinted.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(source.data().as_chunks::<4>().0) {
            let a = src[3] as u32 * tint.a as u32 / 255;
            dst[0] = (tint.r as u32 * a / 255) as u8;
            dst[1] = (tint.g as u32 * a / 255) as u8;
            dst[2] = (tint.b as u32 * a / 255) as u8;
            dst[3] = a as u8;
        }
        let (x, y, w, h) = rect;
        let ox = x + (w - tinted.width() as i32) / 2;
        let oy = y + (h - tinted.height() as i32) / 2;
        self.pixmap.draw_pixmap(
            ox,
            oy,
            tinted.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }

    fn paint(&mut self) {
        let w = self.layout.width;
        let h = self.layout.total_height;
        self.fill(0, 0, w, h, self.theme.neutral);
        let mut y = 0;
        self.paint_title_bar();
        y += self.layout.title_bar;
        self.paint_main(y);
        y += self.layout.main;
        for i in 0..self.view.messages.len() {
            let mh = self.layout.messages[i];
            self.paint_message(i, y, mh);
            y += mh;
        }
        self.paint_button_panel(y);
        y += BUTTON_PANEL_HEIGHT;
        self.paint_throws(y);
    }

    /// The run-mode badge in its fixed style, below the window.
    fn paint_badge(&mut self) {
        let badge = &self.view.badge;
        let (background, text) = badge.colors();
        let (w, y) = (self.layout.width, self.layout.total_height);
        self.fill(0, y, w, BADGE_HEIGHT, background);
        let style = TextStyle { size: BADGE_TEXT_SIZE, bold: badge.bold(), color: text };
        self.label(&badge.text(), style, (0, y, w, BADGE_HEIGHT), Align::Center);
    }

    // ---- title bar ----

    fn paint_title_bar(&mut self) {
        let (w, tbh) = (self.layout.width, self.layout.title_bar);
        let sz = self.sz;
        let t = self.theme;
        self.fill(0, 0, w, tbh, t.strongest);
        let title_style = self.style(sz.text_size_title_large, true, t.text_title);
        let title_x = (tbh - sz.text_size_title_large) / 2;
        let title_width = self.r.fonts.width(&self.view.title, sz.text_size_title_large) as i32;
        self.label(&self.view.title.clone(), title_style, (title_x, 0, title_width + 1, tbh), Align::Left);

        let version_style = self.style(sz.text_size_title_small, false, t.text_weak);
        let version_x = title_width + (tbh - sz.text_size_title_small) / 2;
        let version_y = (sz.text_size_title_large - sz.text_size_title_small) / 2;
        let version_width = self.r.fonts.width(&self.view.version_text, sz.text_size_title_small) as i32;
        self.label(
            &self.view.version_text.clone(),
            version_style,
            (version_x, version_y, version_width + 1, tbh),
            Align::Left,
        );
        if self.view.locked {
            let lock_x = title_width + version_width + (tbh - sz.text_size_title_small) / 2;
            self.icon(|i| &i.lock, t.text_title, (lock_x, 0, tbh, tbh));
        }
        self.icon(|i| &i.exit, t.text_title, (w - tbh, 0, tbh, tbh));
        self.icon(|i| &i.minimize, t.text_title, (w - 2 * tbh, 0, tbh, tbh));
        self.icon(|i| &i.settings, t.text_title, (w - 3 * tbh, 0, tbh, tbh));
    }

    // ---- main area ----

    fn paint_main(&mut self, y: i32) {
        let (w, h) = (self.layout.width, self.layout.main);
        match &self.view.main {
            MainContent::AllAdvancements(rows) => self.paint_all_advancements(rows, y),
            _ if self.view.options.detailed && self.is_triangulation_like() => self.paint_detailed(y),
            MainContent::Blind(b) => self.paint_blind(b, y),
            MainContent::Divine(d) => self.paint_divine(d, y),
            _ if self.view.options.detailed => self.paint_detailed(y),
            _ => {
                self.fill(0, y, w, h, self.theme.slightly_weak);
                self.paint_basic(y);
            }
        }
    }

    /// Failed results always use the basic layout, successful ones follow the view option.
    fn is_triangulation_like(&self) -> bool {
        matches!(self.view.main, MainContent::Triangulation(_) | MainContent::Idle)
    }

    fn coord_spans(&self, x: i32, z: i32, default: Rgba) -> Vec<Span> {
        if !self.view.options.color_code_negative_coords {
            return vec![Span::new(format!("({x}, {z})"), default)];
        }
        let pick = |v: i32| if v < 0 { self.theme.negative } else { default };
        vec![
            Span::new("(", default),
            Span::new(x.to_string(), pick(x)),
            Span::new(", ", default),
            Span::new(z.to_string(), pick(z)),
            Span::new(")", default),
        ]
    }

    /// Fills the single `%s` of a translation with coloured coordinates.
    fn template_with_coords(&self, key: &str, x: i32, z: i32, distance: i32, default: Rgba) -> Vec<Span> {
        let text = self.r.text(key, &[Arg::Str(COORDS_PLACEHOLDER.to_owned()), Arg::Int(distance as i64)]);
        let (before, after) = text.split_once(COORDS_PLACEHOLDER).unwrap_or((&text, ""));
        let mut spans = vec![Span::new(before, default)];
        spans.extend(self.coord_spans(x, z, default));
        spans.push(Span::new(after, default));
        spans
    }

    fn display_coords(&self, p: &PredictionView) -> (i32, i32) {
        match self.view.options.stronghold_display {
            StrongholdDisplayType::FourFour => (16 * p.chunk_x + 4, 16 * p.chunk_z + 4),
            StrongholdDisplayType::EightEight => (16 * p.chunk_x + 8, 16 * p.chunk_z + 8),
            StrongholdDisplayType::Chunk => (p.chunk_x, p.chunk_z),
        }
    }

    fn certainty_text(weight: f64) -> String {
        crate::i18n::format("%.1f%%", &[Arg::Float(weight * 100.0)]).unwrap_or_default()
    }

    fn angle_diff_text(diff: f64) -> String {
        let arrow = if diff > 0.0 { "->" } else { "<-" };
        crate::i18n::format(" (%s %.1f)", &[Arg::Str(arrow.to_owned()), Arg::Float(diff.abs())]).unwrap_or_default()
    }

    fn angle_diff_color(&self, diff: f64) -> Rgba {
        self.map.get(((1.0 - diff.abs() / 180.0) as f32) as f64)
    }

    fn nether_distance(p: &PredictionView) -> i32 {
        p.overworld_distance / 8
    }

    fn paint_basic(&mut self, y: i32) {
        let sz = self.sz;
        let t = self.theme;
        let style = self.style(sz.text_size_medium, false, t.text_slightly_weak);
        let line_h = self.r.fonts.line_height(sz.text_size_medium);
        let x = sz.padding;
        let w = self.layout.width - 2 * sz.padding;
        let mut row_y = y + sz.padding_thin;
        let mut next_row = |this: &mut Self, spans: Vec<Span>| {
            this.spans(&spans, style, (x, row_y, w, line_h), Align::Left);
            row_y += line_h;
        };

        let prediction = match &self.view.main {
            MainContent::Triangulation(p) => p.first(),
            _ => None,
        };
        match (&self.view.main, prediction) {
            (_, Some(p)) => {
                let (dx, dz) = self.display_coords(p);
                let key = if self.view.options.stronghold_display == StrongholdDisplayType::Chunk {
                    "chunk_blocks"
                } else {
                    "location_blocks"
                };
                let main = self.template_with_coords(key, dx, dz, p.overworld_distance, t.text_slightly_weak);
                next_row(self, main);
                let certainty = vec![
                    Span::new(self.r.text("certainty", &[]), t.text_slightly_weak),
                    Span::new(Self::certainty_text(p.weight), self.map.get(p.weight)),
                ];
                next_row(self, certainty);
                if self.view.options.show_nether_coords {
                    let (nx, nz) = (p.chunk_x * 2, p.chunk_z * 2);
                    let nether = self.template_with_coords(
                        "nether_coordinates",
                        nx,
                        nz,
                        Self::nether_distance(p),
                        t.text_slightly_weak,
                    );
                    next_row(self, nether);
                }
                if self.view.options.show_angle_updates {
                    let angle = self.travel_angle_spans(p, true);
                    next_row(self, angle);
                }
            }
            (MainContent::Failed { too_far }, _) => {
                let a = vec![Span::new(self.r.text("could_not_determine", &[]), t.text_slightly_weak)];
                next_row(self, a);
                let reason = if *too_far { "too_far_from_stronghold" } else { "you_probably_misread" };
                let b = vec![Span::new(self.r.text(reason, &[]), t.text_slightly_weak)];
                next_row(self, b);
            }
            _ => {
                let a = vec![Span::new(self.r.text("waiting_f3c", &[]), t.text_slightly_weak)];
                next_row(self, a);
            }
        }
    }

    fn travel_angle_spans(&self, p: &PredictionView, basic: bool) -> Vec<Span> {
        let t = self.theme;
        let angle = if basic {
            crate::i18n::format("%s: %.2f", &[Arg::Str(self.r.text("current_angle", &[])), Arg::Float(p.travel_angle)])
        } else {
            crate::i18n::format("%.2f", &[Arg::Float(p.travel_angle)])
        };
        vec![
            Span::new(angle.unwrap_or_default(), t.text_slightly_weak),
            Span::new(Self::angle_diff_text(p.travel_angle_diff), self.angle_diff_color(p.travel_angle_diff)),
        ]
    }

    /// ColumnLayout: `weights` relative widths across `width` pixels, the last column pinned to the right edge.
    fn columns(width: i32, weights: &[f32]) -> Vec<(i32, i32)> {
        let total: f32 = weights.iter().sum();
        let unit = (width as f32 / total) as i32;
        let extra = ((width as f32 - (unit as f32 * total)) / 2.0) as i32;
        let mut x = extra;
        let mut out = Vec::new();
        for (i, weight) in weights.iter().enumerate() {
            let w = (unit as f32 * weight) as i32;
            if i == weights.len() - 1 {
                x = width - w;
            }
            out.push((x, w));
            x += w;
        }
        out
    }

    fn paint_detailed(&mut self, y: i32) {
        let sz = self.sz;
        let t = self.theme;
        let width = self.layout.width;
        self.fill(0, y, width, self.layout.main, t.neutral);
        let weights: Vec<f32> =
            if self.view.options.show_angle_updates { vec![2.0, 1.0, 1.0, 1.8, 2.5] } else { vec![2.0, 1.0, 1.0, 1.8] };
        let cols = Self::columns(width, &weights);
        let row_h = sz.text_size_medium + sz.padding_thin * 2;

        self.fill(0, y, width, row_h, t.strong);
        self.fill(0, y + row_h - 2, width, 2, t.divider_dark);
        let header_style = self.style(sz.text_size_medium, true, t.text_header);
        let location =
            if self.view.options.stronghold_display == StrongholdDisplayType::Chunk { "chunk" } else { "location" };
        let mut headers = vec![
            self.r.text(location, &[]),
            self.r.text("certainty_2", &[]),
            self.r.text("dist", &[]),
            self.r.text("nether", &[]),
        ];
        if self.view.options.show_angle_updates {
            headers.push(self.r.text("angle", &[]));
        }
        for (header, (cx, cw)) in headers.iter().zip(&cols) {
            self.label(header, header_style, (*cx, y, *cw, row_h), Align::Center);
        }

        let predictions: &[PredictionView] = match &self.view.main {
            MainContent::Triangulation(p) => p,
            _ => &[],
        };
        let cell_style = self.style(sz.text_size_medium, false, t.text_slightly_weak);
        for i in 0..NUM_DETAILED_ROWS {
            let ry = y + row_h * (1 + i as i32);
            self.fill(0, ry, width, row_h, t.slightly_weak);
            self.fill(0, ry + row_h - 1, width, 1, t.divider);
            let Some(p) = predictions.get(i) else { continue };
            let (dx, dz) = self.display_coords(p);
            let distance = if p.player_in_nether { Self::nether_distance(p) } else { p.overworld_distance };
            let nether_x = ((16 * p.chunk_x + 4) as f64 / 8.0).floor() as i32;
            let nether_z = ((16 * p.chunk_z + 4) as f64 / 8.0).floor() as i32;
            let mut cells: Vec<Vec<Span>> = vec![
                self.coord_spans(dx, dz, t.text_slightly_weak),
                vec![Span::new(Self::certainty_text(p.weight), self.map.get(p.weight))],
                vec![Span::new(distance.to_string(), t.text_slightly_weak)],
                self.coord_spans(nether_x, nether_z, t.text_slightly_weak),
            ];
            if self.view.options.show_angle_updates {
                cells.push(self.travel_angle_spans(p, false));
            }
            for (cell, (cx, cw)) in cells.iter().zip(&cols) {
                self.spans(cell, cell_style, (*cx, ry, *cw, row_h), Align::Center);
            }
        }
    }

    fn paint_blind(&mut self, b: &BlindView, y: i32) {
        let sz = self.sz;
        let t = self.theme;
        self.fill(0, y, self.layout.width, self.layout.main, t.slightly_weak);
        let style = self.style(sz.text_size_medium, false, t.text_slightly_weak);
        let line_h = self.r.fonts.line_height(sz.text_size_medium);
        let (x, w) = (sz.padding, self.layout.width - 2 * sz.padding);
        let mut ry = y + sz.padding_thin;

        let coords = self.r.text("blind_coords", &[Arg::Float(b.x), Arg::Float(b.z)]);
        let eval = vec![
            Span::new(coords, t.text_slightly_weak),
            Span::new(self.r.text(&b.evaluation_key, &[]), self.map.get(b.evaluation_value as f64)),
        ];
        self.spans(&eval, style, (x, ry, w, line_h), Align::Left);
        ry += line_h;

        let ratio = (b.highroll_probability / b.optimal_highroll_probability) as f32;
        let certainty = vec![
            Span::new(
                crate::i18n::format("%.1f%% ", &[Arg::Float(b.highroll_probability * 100.0)]).unwrap_or_default(),
                self.map.get(ratio as f64),
            ),
            Span::new(self.r.text("chance_of", &[Arg::Int(b.highroll_threshold as i64)]), t.text_slightly_weak),
        ];
        self.spans(&certainty, style, (x, ry, w, line_h), Align::Left);
        ry += line_h;

        if !b.excellent {
            let direction = self.r.text(
                "blind_direction",
                &[Arg::Float(b.improve_direction * 180.0 / std::f64::consts::PI), Arg::Float(b.improve_distance)],
            );
            self.label(&direction, style, (x, ry, w, line_h), Align::Left);
        }
    }

    fn paint_divine(&mut self, d: &DivineView, y: i32) {
        let sz = self.sz;
        let t = self.theme;
        let width = self.layout.width;
        self.fill(0, y, width, self.layout.main, t.slightly_weak);
        let n = d.safe.len().max(d.highroll.len()).max(1);
        let mut weights = vec![0.9];
        weights.extend(std::iter::repeat_n(1.0, n));
        let inner = width - 2 * sz.padding;
        let cols = Self::columns(inner, &weights);
        let plain = self.style(sz.text_size_medium, false, t.text_slightly_weak);
        let bold = self.style(sz.text_size_medium, true, t.text_slightly_weak);
        let row_h = sz.text_size_medium;
        let line = |this: &mut Self, ry: i32, head: String, cells: Vec<(String, TextStyle)>| {
            this.label(&head, plain, (sz.padding + cols[0].0, ry, cols[0].1, row_h), Align::Right);
            for (i, (text, style)) in cells.iter().enumerate() {
                let (cx, cw) = cols[i + 1];
                this.label(text, *style, (sz.padding + cx, ry, cw, row_h), Align::Center);
            }
        };
        let fossil = self.r.text("fossil_number", &[Arg::Int(d.fossil_x as i64)]);
        let top = y + sz.padding_thin;
        line(self, top, fossil, (0..n).map(|i| (format!("s{}", i + 1), bold)).collect());
        let coord = |c: &(i32, i32)| format!("({}, {})", c.0, c.1);
        line(self, top + row_h, self.r.text("divine_safe", &[]), d.safe.iter().map(|c| (coord(c), plain)).collect());
        line(
            self,
            top + 2 * row_h,
            self.r.text("divine_highroll", &[]),
            d.highroll.iter().map(|c| (coord(c), plain)).collect(),
        );
    }

    fn paint_all_advancements(&mut self, rows: &[AllAdvancementsRow], y: i32) {
        let sz = self.sz;
        let t = self.theme;
        let width = self.layout.width;
        let row_h = sz.text_size_medium + sz.padding_thin * 2;
        self.fill(0, y, width, row_h, t.strong);
        let header = self.style(sz.text_size_medium, true, t.text_header);
        let cells = rows.iter().map(|r| r.cells.len()).max().unwrap_or(1).max(1) as i32;
        let cell_w = (width * 2 / 3) / cells;
        for (c, key) in ["location", "nether", "angle"].iter().take(cells as usize).enumerate() {
            self.label(
                &self.r.text(key, &[]),
                header,
                (width / 3 + cell_w * c as i32, y, cell_w, row_h),
                Align::Center,
            );
        }
        let style = self.style(sz.text_size_medium, false, t.text_slightly_weak);
        for (i, row) in rows.iter().enumerate() {
            let ry = y + row_h * (1 + i as i32);
            self.fill(0, ry, width, row_h, t.slightly_weak);
            self.fill(0, ry + row_h - 1, width, 1, t.divider);
            self.label(&row.name, style, (sz.padding, ry, width / 3, row_h), Align::Left);
            for (c, cell) in row.cells.iter().enumerate() {
                self.label(cell, style, (width / 3 + cell_w * c as i32, ry, cell_w, row_h), Align::Center);
            }
        }
    }

    // ---- information messages ----

    fn paint_message(&mut self, index: usize, y: i32, height: i32) {
        let sz = self.sz;
        let t = self.theme;
        let message = &self.view.messages[index];
        let width = self.layout.width;
        self.fill(0, y, width, height, t.neutral);
        self.fill(0, y + height - 1, width, 1, t.divider);
        let tint = t.text_neutral;
        let which: fn(&Icons) -> &Pixmap = match message.severity {
            Severity::Info => |i| &i.info,
            Severity::Warning | Severity::Error => |i| &i.warning,
        };
        self.icon(
            which,
            tint,
            (
                MESSAGE_ICON_MARGIN_X,
                y + MESSAGE_ICON_MARGIN_Y,
                MESSAGE_ICON_SIZE,
                height - 1 - 2 * MESSAGE_ICON_MARGIN_Y,
            ),
        );
        let style = self.style(sz.text_size_small, false, tint);
        let text_x = MESSAGE_ICON_SIZE + 2 * MESSAGE_ICON_MARGIN_X;
        let lines = wrap(&self.r.fonts, &message.message, sz.text_size_small, width - text_x);
        let line_h = self.r.fonts.line_height(sz.text_size_small);
        for (i, line) in lines.iter().enumerate() {
            self.label(line, style, (text_x, y + i as i32 * line_h, width - text_x, line_h), Align::Left);
        }
    }

    // ---- buttons and throws ----

    fn paint_button_panel(&mut self, y: i32) {
        let sz = self.sz;
        let t = self.theme;
        let width = self.layout.width;
        self.fill(0, y, width, BUTTON_PANEL_HEIGHT, t.strong);
        self.fill(0, y, width, 1, t.divider_dark);
        let medium = sz.text_size_medium;
        let label = self.r.text("ender_eye_throws", &[]);
        let label_w = self.r.fonts.width(&label, medium).ceil() as i32 + 1;
        let names = [self.r.text("undo", &[]), self.r.text("redo", &[]), self.r.text("reset", &[])];
        let button_w: Vec<i32> = names.iter().map(|n| self.r.fonts.width(n, medium).ceil() as i32 + 16).collect();
        let available = width - sz.padding;
        // GridBagLayout shares the leftover width equally between label, glue and the three buttons.
        let extra = (available - label_w - button_w.iter().sum::<i32>()) / 5;
        self.label(
            &label,
            self.style(medium, true, t.text_header),
            (sz.padding, y + 1, label_w, BUTTON_PANEL_HEIGHT - 1),
            Align::Left,
        );
        let dim = t.text_header.interpolate(t.strong, 0.3);
        let mut x = sz.padding + label_w + extra * 2;
        for (name, w) in names.iter().zip(&button_w) {
            let cell = w + extra;
            self.label(name, self.style(medium, false, dim), (x, y + 1, cell, BUTTON_PANEL_HEIGHT - 1), Align::Center);
            x += cell;
        }
    }

    fn paint_throws(&mut self, mut y: i32) {
        let sz = self.sz;
        let t = self.theme;
        let width = self.layout.width;
        let row_h = self.layout.throw_row;
        let w = width - row_h;
        let errors = self.view.options.show_angle_errors;
        let parts = if errors { 4 } else { 3 };
        let part = w / parts;

        self.fill(0, y, width, self.layout.throws_header, t.strong);
        self.fill(0, y + self.layout.throws_header - 2, width, 2, t.divider_dark);
        let header = self.style(sz.text_size_small, true, t.text_header);
        let mut titles = vec!["x".to_owned(), "z".to_owned(), self.r.text("angle", &[])];
        if errors {
            titles.push(self.r.text("error", &[]));
        }
        for (i, title) in titles.iter().enumerate() {
            self.label(title, header, (part * i as i32, y - 1, part, row_h), Align::Center);
        }
        y += self.layout.throws_header;

        if let Some(fossil) = self.view.divine_fossil {
            self.fill(0, y, width, row_h, t.divider);
            self.fill(0, y + row_h - 1, width, 1, t.divider_dark);
            let text =
                format!("{}{}", self.r.text("divine", &[]), self.r.text("fossil_number", &[Arg::Int(fossil as i64)]));
            self.label(
                &text,
                self.style(sz.text_size_small, false, t.text_slightly_strong),
                (0, y, w, row_h),
                Align::Center,
            );
            self.paint_remove_button(w, y, row_h, t.divider, t.text_slightly_strong);
            y += row_h;
        }

        for i in 0..self.layout.throw_rows {
            self.fill(0, y, width, row_h, t.neutral);
            self.fill(0, y + row_h - 1, width, 1, t.divider);
            if let Some(row) = self.view.throws.get(i) {
                self.paint_throw(row, y, part, w, row_h);
            }
            y += row_h;
        }
    }

    fn paint_remove_button(&mut self, x: i32, y: i32, size: i32, bg: Rgba, fg: Rgba) {
        self.fill(x, y, size, size - 1, bg);
        let style = self.style(self.sz.text_size_small, false, fg);
        self.label("-", style, (x, y, size, size - 1), Align::Center);
    }

    fn paint_throw(&mut self, row: &ThrowRow, y: i32, part: i32, w: i32, h: i32) {
        let sz = self.sz;
        let t = self.theme;
        let style = self.style(sz.text_size_small, false, t.text_neutral);
        let f2 = |v: f64| crate::i18n::format("%.2f", &[Arg::Float(v)]).unwrap_or_default();
        self.label(&f2(row.x), style, (0, y, part, h), Align::Center);
        self.label(&f2(row.z), style, (part, y, part, h), Align::Center);

        let correction = match row.correction {
            Correction::None => None,
            Correction::Increments(0) => None,
            Correction::Increments(n) => Some((format!("{n:+}"), n > 0)),
            Correction::HalfIncrements(halves) => Some((format!("{:+.1}", f64::from(halves) / 2.0), halves > 0)),
            Correction::Degrees(d) if d.abs() < 1e-7 => None,
            Correction::Degrees(d) => {
                let two = crate::i18n::format("%.2f", &[Arg::Float(d)]).unwrap_or_default();
                let fmt = if (two.parse::<f64>().unwrap_or(f64::NAN) - d).abs() < 1e-7 { "%+.2f" } else { "%+.3f" };
                Some((crate::i18n::format(fmt, &[Arg::Float(d)]).unwrap_or_default(), d > 0.0))
            }
        };
        let angle = f2(row.angle_without_correction);
        match correction {
            Some((text, positive)) => {
                let unit = part * 3 / 4;
                let dx = part / 8;
                self.label(&angle, style, (2 * part - dx, y, unit, h), Align::Right);
                let color = if positive { t.positive } else { t.negative };
                self.label(
                    &text,
                    self.style(sz.text_size_small, false, color),
                    (2 * part + unit - dx, y, unit, h),
                    Align::Left,
                );
            }
            None => self.label(&angle, style, (2 * part, y, part, h), Align::Center),
        }
        if self.view.options.show_angle_errors {
            if let Some(error) = row.error {
                let fmt = if row.kind == ThrowKind::Boat { "%.4f" } else { "%.3f" };
                let text = crate::i18n::format(fmt, &[Arg::Float(error)]).unwrap_or_default();
                self.label(&text, style, (3 * part, y, part, h), Align::Center);
            }
        }
        self.paint_remove_button(w, y, h, t.neutral, t.text_neutral);
        let dot = match row.kind {
            ThrowKind::Normal => None,
            ThrowKind::AltStd => Some(Rgba::rgb(255, 0, 0)),
            ThrowKind::Manual => Some(Rgba::rgb(0, 255, 255)),
            ThrowKind::Boat => Some(Rgba::rgb(0, 255, 0)),
        };
        if let Some(color) = dot {
            self.fill(2, y + 2, 3, 3, color);
        }
        if row.zoomed {
            let zoomed = self.style(sz.text_size_tiny, true, t.text_neutral);
            self.label(ZOOMED_MARKER, zoomed, (part - h, y, h, h), Align::Center);
        }
        match row.status {
            ThrowStatus::Normal | ThrowStatus::Trusted => {}
            ThrowStatus::Suspected => self.fill(2, y + h - 6, 3, 3, SUSPECTED_COLOR),
            ThrowStatus::Ignored => self.fill(part / 4, y + h / 2, w - part / 2, 1, t.text_neutral),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fitting_size;

    #[test]
    fn long_text_gets_smaller_but_stays_readable() {
        let width = |size: i32| size as f32 * 10.0;
        assert_eq!(fitting_size(20, 300.0, width), 20);
        assert_eq!(fitting_size(20, 155.0, width), 15);
        assert_eq!(fitting_size(20, 10.0, width), 11);
    }
}
