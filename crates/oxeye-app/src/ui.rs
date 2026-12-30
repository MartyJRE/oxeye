//! Paints the main window with the same structure and pixel metrics as the Swing panels under
//! `gui/mainwindow/`. Everything is drawn at absolute positions inside one `Ui`, so the layout code mirrors
//! what the Java layout managers compute.

use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontId, Galley, Painter, Pos2, Rect, Sense, Ui, Vec2, ViewportCommand,
};
use oxeye_core::model::datastate::alladvancements::AllAdvancementsStructureType as Structure;
use oxeye_core::model::datastate::boat::BoatState;
use oxeye_services::i18n::{Arg, I18n};
use oxeye_services::overlay::{
    BlindView, DivineView, MainContent, PredictionView, Severity, SizePreference, StrongholdDisplayType, ThrowKind,
    ThrowRow, ThrowStatus, ViewOptions, SUSPECTED_COLOR,
};
use oxeye_services::theme::{ColorMap, Rgba, Theme};

use crate::assets::{Icon, Icons};
use crate::badge::{paint_badge, BADGE_HEIGHT_POINTS};
use crate::view::{self, AaRowView, MainView, MessageView};

pub const WINDOW_ROUNDING: u8 = 7;
const BUTTON_PANEL_HEIGHT: f32 = 24.0;
const MIN_VISIBLE_THROWS: usize = 3;
const MESSAGE_ICON_MARGIN_X: f32 = 6.0;
const MESSAGE_ICON_MARGIN_Y: f32 = 4.0;
const MESSAGE_ICON_SIZE: f32 = 18.0;
const AA_ICON_SIZE: f32 = 24.0;
const BOLD_OFFSET: f32 = 0.6;

pub fn color(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// What a click in the window asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    Undo,
    Redo,
    Reset,
    RemoveThrow(usize),
    ToggleIgnoreThrow(usize),
    ToggleTrustThrow(usize),
    RemoveFossil,
    RemoveStructure(Structure),
    OpenSettings,
    OpenNotifications,
    OpenAbout,
    Minimize,
    Close,
}

pub struct FrameParams<'a> {
    pub view: &'a MainView,
    pub i18n: &'a I18n,
    pub icons: &'a Icons,
    /// A newer release exists: shows the pulsing notifications button.
    pub update_available: bool,
    /// 0.75 for the translucent window setting.
    pub opacity: f32,
    pub time_secs: f64,
    /// False for previews, whose title bar must not drag the window.
    pub interactive: bool,
}

pub struct FrameOutput {
    pub actions: Vec<UiAction>,
    /// The size the window should have, in points.
    pub size: Vec2,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone)]
struct Span {
    text: String,
    color: Rgba,
}

impl Span {
    fn new(text: impl Into<String>, color: Rgba) -> Self {
        Self { text: text.into(), color }
    }
}

/// Heights of the stacked panels.
struct Layout {
    width: f32,
    title_bar: f32,
    main: f32,
    messages: Vec<f32>,
    throw_row: f32,
    throw_rows: usize,
    total_height: f32,
}

/// How far text may shrink to fit its cell.
const SMALLEST_TEXT_SCALE: f32 = 0.55;

struct Canvas<'a> {
    ui: &'a Ui,
    painter: Painter,
    theme: &'a Theme,
    icons: &'a Icons,
    i18n: &'a I18n,
    sz: SizePreference,
    map: ColorMap,
    actions: Vec<UiAction>,
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
}

impl Canvas<'_> {
    fn fill(&self, rect: Rect, c: Rgba) {
        self.painter.rect_filled(rect, 0.0, color(c));
    }

    fn fill_rounded(&self, rect: Rect, radius: CornerRadius, c: Rgba) {
        self.painter.rect_filled(rect, radius, color(c));
    }

    fn t(&self, key: &str, args: &[Arg]) -> String {
        self.i18n.get(key, args).unwrap_or_else(|_| key.to_owned())
    }

    fn galley(&self, spans: &[Span], size: f32, wrap: Option<TextWrapping>) -> Arc<Galley> {
        let mut job = LayoutJob::default();
        for span in spans {
            job.append(
                &span.text,
                0.0,
                TextFormat { font_id: FontId::proportional(size), color: color(span.color), ..Default::default() },
            );
        }
        if let Some(wrap) = wrap {
            job.wrap = wrap;
        }
        self.painter.layout_job(job)
    }

    fn text_width(&self, text: &str, size: f32, bold: bool) -> f32 {
        self.galley(&[Span::new(text, Rgba::WHITE)], size, None).size().x + if bold { BOLD_OFFSET } else { 0.0 }
    }

    fn line_height(&self, size: f32) -> f32 {
        self.galley(&[Span::new("A", Rgba::WHITE)], size, None).size().y
    }

    fn paint_galley(&self, galley: Arc<Galley>, pos: Pos2, bold: bool) {
        self.painter.galley(pos, galley.clone(), Color32::WHITE);
        // Java emboldens the regular face; overdraw to get the same effect.
        if bold {
            self.painter.galley(pos + Vec2::new(BOLD_OFFSET, 0.0), galley, Color32::WHITE);
        }
    }

    /// Draws coloured runs inside `rect`, vertically centred. Text that does not fit is drawn smaller, and only cut with an
    /// ellipsis when it would become unreadable: a cut coordinate is worse than a small one.
    fn spans(&self, spans: &[Span], size: f32, bold: bool, rect: Rect, align: Align) {
        let max_width = (rect.width() - if bold { BOLD_OFFSET } else { 0.0 }).max(1.0);
        let full_width = self.galley(spans, size, None).size().x;
        let size = if full_width > max_width {
            // A little less than the exact fit, since glyph widths are rounded.
            (size * max_width / full_width * 0.98).max(size * SMALLEST_TEXT_SCALE)
        } else {
            size
        };
        let wrap = TextWrapping { max_width, max_rows: 1, break_anywhere: true, ..Default::default() };
        let galley = self.galley(spans, size, Some(wrap));
        let w = galley.size().x;
        let x = match align {
            Align::Left => rect.left(),
            Align::Center => rect.center().x - w / 2.0,
            Align::Right => rect.right() - w,
        };
        let y = rect.center().y - galley.size().y / 2.0;
        self.paint_galley(galley, Pos2::new(x, y), bold);
    }

    fn label(&self, text: &str, c: Rgba, size: f32, bold: bool, rect: Rect, align: Align) {
        self.spans(&[Span::new(text, c)], size, bold, rect, align);
    }

    fn icon(&self, icon: Icon, tint: Option<Rgba>, rect: Rect) {
        let texture = self.icons.get(icon);
        let target = Rect::from_center_size(rect.center(), texture.resolution_vec2());
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        self.painter.image(texture.id(), target, uv, tint.map_or(Color32::WHITE, color));
    }

    fn click(&self, id: impl std::hash::Hash + std::fmt::Debug, rect: Rect) -> egui::Response {
        let response = self.ui.interact(rect, self.ui.scope_id().with(id), Sense::click());
        if response.hovered() {
            self.ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        response
    }

    /// A `FlatButton` background: `bg`, or `hover` under the pointer. Returns whether it is hovered.
    fn flat_button(
        &mut self,
        id: impl std::hash::Hash + std::fmt::Debug,
        rect: Rect,
        bg: Rgba,
        hover: Rgba,
        action: UiAction,
    ) -> bool {
        let response = self.click(id, rect);
        self.fill(rect, if response.hovered() { hover } else { bg });
        if response.clicked() {
            self.actions.push(action);
        }
        response.hovered()
    }

    fn coord_spans(&self, options: &ViewOptions, x: i32, z: i32, default: Rgba) -> Vec<Span> {
        if !options.color_code_negative_coords {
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
}

/// `ColumnLayout`: `weights` relative widths across `width` pixels, the last column pinned to the right edge.
fn columns(width: f32, weights: &[f32]) -> Vec<(f32, f32)> {
    let total: f32 = weights.iter().sum();
    let unit = (width / total).trunc();
    let extra = ((width - unit * total) / 2.0).trunc();
    let mut x = extra;
    let mut out = Vec::new();
    for (i, weight) in weights.iter().enumerate() {
        let w = (unit * weight).trunc();
        if i == weights.len() - 1 {
            x = width - w;
        }
        out.push((x, w));
        x += w;
    }
    out
}

fn message_spans(message: &MessageView, default: Rgba) -> Vec<Span> {
    message.segments.iter().map(|s| Span::new(s.text.clone(), s.color.unwrap_or(default))).collect()
}

fn aa_row_height(sz: &SizePreference) -> f32 {
    AA_ICON_SIZE.max((sz.text_size_medium + sz.padding_thin * 2) as f32) + 1.0
}

fn aa_header_height(sz: &SizePreference) -> f32 {
    (sz.text_size_medium + sz.padding_thin * 2 + 2) as f32
}

fn message_height(c: &Canvas, message: &MessageView, width: f32) -> f32 {
    let wrap =
        TextWrapping { max_width: width - 2.0 * MESSAGE_ICON_MARGIN_X - MESSAGE_ICON_SIZE, ..Default::default() };
    let spans = message_spans(message, c.theme.text_neutral);
    let text_height = c.galley(&spans, c.sz.text_size_small as f32, Some(wrap)).size().y;
    text_height.max(MESSAGE_ICON_SIZE + 2.0 * MESSAGE_ICON_MARGIN_Y) + 1.0
}

fn compute_layout(c: &Canvas, view: &MainView) -> Layout {
    let o = &view.overlay.options;
    let sz = c.sz;
    let extra = if o.show_angle_updates && o.detailed { sz.angle_column_width } else { 0 };
    let width = (sz.width + extra) as f32;
    let title_bar = (sz.text_size_title_large + sz.padding_title * 2 + 1) as f32;
    let row = (sz.padding + sz.text_size_medium) as f32;
    let main = match &view.overlay.main {
        MainContent::AllAdvancements(_) => aa_header_height(&sz) + view.aa_rows.len() as f32 * aa_row_height(&sz),
        _ if !o.detailed => {
            let labels = if o.show_angle_updates { 4.0 } else { 3.0 };
            labels * row + (labels - 1.0) * sz.padding_thin as f32
        }
        _ => (1 + view::DETAILED_ROWS) as f32 * row,
    };
    let messages: Vec<f32> = view.messages.iter().map(|m| message_height(c, m, width)).collect();
    let throw_row = (sz.text_size_small + sz.padding_thin * 2) as f32;
    let divine = usize::from(view.overlay.divine_fossil.is_some());
    let throw_rows = (MIN_VISIBLE_THROWS - divine).max(view.overlay.throws.len());
    let total_height = title_bar
        + main
        + messages.iter().sum::<f32>()
        + BUTTON_PANEL_HEIGHT
        + throw_row * (1 + divine + throw_rows) as f32
        + BADGE_HEIGHT_POINTS;
    Layout { width, title_bar, main, messages, throw_row, throw_rows, total_height }
}

/// Draws the whole window into `ui`, whose top left corner is the window's.
pub fn draw_main_window(ui: &mut Ui, params: &FrameParams) -> FrameOutput {
    let view = params.view;
    let theme = &view.overlay.theme;
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(params.opacity);
    let mut c = Canvas {
        ui,
        painter,
        theme,
        icons: params.icons,
        i18n: params.i18n,
        sz: view.overlay.options.size.preference(),
        map: theme.certainty_color_map(),
        actions: Vec::new(),
    };
    let layout = compute_layout(&c, view);
    let origin = ui.max_rect().min;

    let mut y = origin.y;
    paint_title_bar(&mut c, &layout, origin, params);
    y += layout.title_bar;
    paint_main(&mut c, &layout, view, Pos2::new(origin.x, y));
    y += layout.main;
    for (message, height) in view.messages.iter().zip(&layout.messages) {
        paint_message(&c, message, Pos2::new(origin.x, y), layout.width, *height);
        y += height;
    }
    paint_button_panel(&mut c, &layout, Pos2::new(origin.x, y));
    y += BUTTON_PANEL_HEIGHT;
    paint_throws(&mut c, &layout, view, Pos2::new(origin.x, y));
    y = origin.y + layout.total_height - BADGE_HEIGHT_POINTS;

    // Drawn with the window's own painter, so neither the translucent setting nor the theme reaches it.
    let corners = CornerRadius { nw: 0, ne: 0, sw: WINDOW_ROUNDING, se: WINDOW_ROUNDING };
    let badge_rect = rect(origin.x, y, layout.width, BADGE_HEIGHT_POINTS);
    paint_badge(c.ui.painter(), badge_rect, &view.overlay.badge, corners);

    FrameOutput { actions: c.actions, size: Vec2::new(layout.width, layout.total_height) }
}

// ---- title bar ----

fn paint_title_bar(c: &mut Canvas, layout: &Layout, origin: Pos2, params: &FrameParams) {
    let view = params.view;
    let (w, tbh) = (layout.width, layout.title_bar);
    let sz = c.sz;
    let t = c.theme;
    let bar = rect(origin.x, origin.y, w, tbh);
    c.fill_rounded(bar, CornerRadius { nw: WINDOW_ROUNDING, ne: WINDOW_ROUNDING, sw: 0, se: 0 }, t.strongest);

    let drag = c.ui.interact(bar, c.ui.scope_id().with("title-bar"), Sense::click_and_drag());
    if params.interactive && drag.drag_started_by(egui::PointerButton::Primary) {
        c.ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }

    let large = sz.text_size_title_large as f32;
    let small = sz.text_size_title_small as f32;
    let title = &view.overlay.title;
    let title_width = c.text_width(title, large, true).trunc();
    let title_x = (tbh - large) / 2.0;
    c.label(title, t.text_title, large, true, rect(origin.x + title_x, origin.y, title_width + 1.0, tbh), Align::Left);

    let version = &view.overlay.version_text;
    let version_width = c.text_width(version, small, false).trunc();
    let version_x = title_width + (tbh - small) / 2.0;
    let version_y = (large - small) / 2.0;
    c.label(
        version,
        t.text_weak,
        small,
        false,
        rect(origin.x + version_x, origin.y + version_y, version_width + 1.0, tbh),
        Align::Left,
    );
    if c.click("version", rect(origin.x + version_x, origin.y, version_width + 1.0, tbh)).clicked() {
        c.actions.push(UiAction::OpenAbout);
    }

    if view.overlay.locked {
        let lock_x = title_width + version_width + (tbh - small) / 2.0;
        c.icon(Icon::Lock, Some(t.text_title), rect(origin.x + lock_x, origin.y, tbh, tbh));
    }

    // Right to left in the order Java adds them; hidden ones take no room.
    let button = |c: &mut Canvas, id: &str, icon: Icon, hover: Rgba, bg: Rgba, action: UiAction, x: f32| {
        let r = rect(origin.x + x, origin.y, tbh, tbh);
        let corner =
            if id == "exit" { CornerRadius { nw: 0, ne: WINDOW_ROUNDING, sw: 0, se: 0 } } else { CornerRadius::ZERO };
        let response = c.click(id, r);
        c.fill_rounded(r, corner, if response.hovered() { hover } else { bg });
        c.icon(icon, Some(t.text_title), r);
        if response.clicked() {
            c.actions.push(action);
        }
    };
    let mut x = w - tbh;
    button(c, "exit", Icon::Exit, t.exit_button_hover, t.strongest, UiAction::Close, x);
    x -= tbh;
    button(c, "minimize", Icon::Minimize, t.divider, t.strongest, UiAction::Minimize, x);
    x -= tbh;
    button(c, "settings", Icon::Settings, t.divider, t.strongest, UiAction::OpenSettings, x);
    x -= tbh;
    if params.update_available {
        let pulse = (0.5 - 0.5 * oxeye_core::math::cos(2.0 * std::f64::consts::PI * params.time_secs)) as f32;
        let pulsing = t.strongest.interpolate(Rgba::rgb(200, 200, 0), pulse);
        button(c, "notifications", Icon::Notifications, pulsing, pulsing, UiAction::OpenNotifications, x);
        x -= tbh;
    }
    if view.boat.visible {
        let (icon, meaning) = match view.boat.state {
            BoatState::Error => (Icon::BoatRed, "boat.error"),
            BoatState::Measuring => (Icon::BoatBlue, "boat.measuring"),
            BoatState::Valid => (Icon::BoatGreen, "boat.valid"),
            BoatState::None => (Icon::BoatGray, "boat.none"),
        };
        let area = rect(origin.x + x, origin.y, tbh, tbh);
        c.icon(icon, None, area);
        let id = c.ui.scope_id().with("boat-state");
        c.ui.interact(area, id, egui::Sense::hover()).on_hover_text(c.t(meaning, &[]));
        x -= tbh;
    }
    if view.boat.mod360_visible {
        c.icon(Icon::Mod360, None, rect(origin.x + x, origin.y, tbh, tbh));
    }
}

// ---- main area ----

fn paint_main(c: &mut Canvas, layout: &Layout, view: &MainView, origin: Pos2) {
    let options = &view.overlay.options;
    match &view.overlay.main {
        MainContent::AllAdvancements(_) => paint_all_advancements(c, layout, view, origin),
        MainContent::Triangulation(predictions) if options.detailed => {
            paint_detailed(c, layout, view, predictions, origin)
        }
        MainContent::Idle if options.detailed => paint_detailed(c, layout, view, &[], origin),
        MainContent::Blind(blind) => paint_blind(c, layout, blind, origin),
        MainContent::Divine(divine) => paint_divine(c, layout, divine, origin),
        main => {
            c.fill(rect(origin.x, origin.y, layout.width, layout.main), c.theme.slightly_weak);
            let prediction = match main {
                MainContent::Triangulation(p) => p.first(),
                _ => None,
            };
            paint_basic(c, layout, view, main, prediction, origin);
        }
    }
}

fn nether_distance(p: &PredictionView) -> i32 {
    p.overworld_distance / 8
}

fn travel_angle_spans(c: &Canvas, p: &PredictionView, basic: bool) -> Vec<Span> {
    let angle = if basic {
        let label = c.t("current_angle", &[]);
        oxeye_services::i18n::format("%s: %.2f", &[Arg::Str(label), Arg::Float(p.travel_angle)])
    } else {
        oxeye_services::i18n::format("%.2f", &[Arg::Float(p.travel_angle)])
    };
    let diff_color = c.map.get(f64::from((1.0 - p.travel_angle_diff.abs() / 180.0) as f32));
    vec![
        Span::new(angle.unwrap_or_default(), c.theme.text_slightly_weak),
        Span::new(view::angle_diff_text(p.travel_angle_diff), diff_color),
    ]
}

/// Fills the single `%s` of a translation with coordinates, which may be coloured.
fn template_with_coords(c: &Canvas, key: &str, coords: Vec<Span>, distance: i32, default: Rgba) -> Vec<Span> {
    const PLACEHOLDER: &str = "\u{1}";
    let text = c.t(key, &[Arg::Str(PLACEHOLDER.to_owned()), Arg::Int(distance.into())]);
    let (before, after) = text.split_once(PLACEHOLDER).unwrap_or((&text, ""));
    let mut spans = vec![Span::new(before, default)];
    spans.extend(coords);
    spans.push(Span::new(after, default));
    spans
}

fn paint_basic(
    c: &Canvas,
    layout: &Layout,
    view: &MainView,
    main: &MainContent,
    prediction: Option<&PredictionView>,
    origin: Pos2,
) {
    let sz = c.sz;
    let t = c.theme;
    let options = &view.overlay.options;
    let size = sz.text_size_medium as f32;
    let width = layout.width - 2.0 * sz.padding as f32;
    let line_h = c.line_height(size);
    let x = origin.x + sz.padding as f32;
    let mut y = origin.y + sz.padding_thin as f32;
    let mut row = |spans: Vec<Span>| {
        c.spans(&spans, size, false, rect(x, y, width, line_h), Align::Left);
        y += line_h;
    };
    match (main, prediction) {
        (_, Some(p)) => {
            let (dx, dz) = view::display_coords(options, p);
            let key = if options.stronghold_display == StrongholdDisplayType::Chunk {
                "chunk_blocks"
            } else {
                "location_blocks"
            };
            let coords = c.coord_spans(options, dx, dz, t.text_slightly_weak);
            row(template_with_coords(c, key, coords, p.overworld_distance, t.text_slightly_weak));
            row(vec![
                Span::new(c.t("certainty", &[]), t.text_slightly_weak),
                Span::new(view::certainty_text(p.weight), c.map.get(p.weight)),
            ]);
            if options.show_nether_coords {
                let coords = c.coord_spans(options, p.chunk_x * 2, p.chunk_z * 2, t.text_slightly_weak);
                row(template_with_coords(c, "nether_coordinates", coords, nether_distance(p), t.text_slightly_weak));
            }
            if options.show_angle_updates {
                row(travel_angle_spans(c, p, true));
            }
        }
        (MainContent::Failed { too_far }, _) => {
            row(vec![Span::new(c.t("could_not_determine", &[]), t.text_slightly_weak)]);
            let reason = if *too_far { "too_far_from_stronghold" } else { "you_probably_misread" };
            row(vec![Span::new(c.t(reason, &[]), t.text_slightly_weak)]);
        }
        _ => row(vec![Span::new(c.t("waiting_f3c", &[]), t.text_slightly_weak)]),
    }
}

fn paint_detailed(c: &mut Canvas, layout: &Layout, view: &MainView, predictions: &[PredictionView], origin: Pos2) {
    let sz = c.sz;
    let t = c.theme;
    let options = &view.overlay.options;
    let width = layout.width;
    c.fill(rect(origin.x, origin.y, width, layout.main), t.neutral);
    let weights: &[f32] = if options.show_angle_updates { &[2.0, 1.0, 1.0, 1.8, 2.5] } else { &[2.0, 1.0, 1.0, 1.8] };
    let cols = columns(width, weights);
    let size = sz.text_size_medium as f32;
    let row_h = (sz.text_size_medium + sz.padding_thin * 2) as f32;

    c.fill(rect(origin.x, origin.y, width, row_h), t.strong);
    c.fill(rect(origin.x, origin.y + row_h - 2.0, width, 2.0), t.divider_dark);
    let location = if options.stronghold_display == StrongholdDisplayType::Chunk { "chunk" } else { "location" };
    let mut headers = vec![c.t(location, &[]), c.t("certainty_2", &[]), c.t("dist", &[]), c.t("nether", &[])];
    if options.show_angle_updates {
        headers.push(c.t("angle", &[]));
    }
    for (header, (cx, cw)) in headers.iter().zip(&cols) {
        c.label(header, t.text_header, size, true, rect(origin.x + cx, origin.y, *cw, row_h), Align::Center);
    }
    for i in 0..view::DETAILED_ROWS {
        let ry = origin.y + row_h * (1 + i) as f32;
        c.fill(rect(origin.x, ry, width, row_h), t.slightly_weak);
        c.fill(rect(origin.x, ry + row_h - 1.0, width, 1.0), t.divider);
        let Some(p) = predictions.get(i) else { continue };
        let (dx, dz) = view::display_coords(options, p);
        let distance = if p.player_in_nether { nether_distance(p) } else { p.overworld_distance };
        let nether_x = ((16 * p.chunk_x + 4) as f64 / 8.0).floor() as i32;
        let nether_z = ((16 * p.chunk_z + 4) as f64 / 8.0).floor() as i32;
        let mut cells = vec![
            c.coord_spans(options, dx, dz, t.text_slightly_weak),
            vec![Span::new(view::certainty_text(p.weight), c.map.get(p.weight))],
            vec![Span::new(distance.to_string(), t.text_slightly_weak)],
            c.coord_spans(options, nether_x, nether_z, t.text_slightly_weak),
        ];
        if options.show_angle_updates {
            cells.push(travel_angle_spans(c, p, false));
        }
        for (cell, (cx, cw)) in cells.iter().zip(&cols) {
            c.spans(cell, size, false, rect(origin.x + cx, ry, *cw, row_h), Align::Center);
        }
    }
}

fn paint_blind(c: &Canvas, layout: &Layout, b: &BlindView, origin: Pos2) {
    let sz = c.sz;
    let t = c.theme;
    c.fill(rect(origin.x, origin.y, layout.width, layout.main), t.slightly_weak);
    let size = sz.text_size_medium as f32;
    let line_h = c.line_height(size);
    let (x, w) = (origin.x + sz.padding as f32, layout.width - 2.0 * sz.padding as f32);
    let mut y = origin.y + sz.padding_thin as f32;

    let coords = c.t("blind_coords", &[Arg::Float(b.x), Arg::Float(b.z)]);
    let eval = vec![
        Span::new(coords, t.text_slightly_weak),
        Span::new(c.t(&b.evaluation_key, &[]), c.map.get(f64::from(b.evaluation_value))),
    ];
    c.spans(&eval, size, false, rect(x, y, w, line_h), Align::Left);
    y += line_h;

    let ratio = (b.highroll_probability / b.optimal_highroll_probability) as f32;
    let certainty = vec![
        Span::new(
            oxeye_services::i18n::format("%.1f%% ", &[Arg::Float(b.highroll_probability * 100.0)]).unwrap_or_default(),
            c.map.get(f64::from(ratio)),
        ),
        Span::new(c.t("chance_of", &[Arg::Int(b.highroll_threshold as i64)]), t.text_slightly_weak),
    ];
    c.spans(&certainty, size, false, rect(x, y, w, line_h), Align::Left);
    y += line_h;

    if !b.excellent {
        let direction = c.t(
            "blind_direction",
            &[Arg::Float(b.improve_direction * 180.0 / std::f64::consts::PI), Arg::Float(b.improve_distance)],
        );
        c.label(&direction, t.text_slightly_weak, size, false, rect(x, y, w, line_h), Align::Left);
    }
}

fn paint_divine(c: &Canvas, layout: &Layout, d: &DivineView, origin: Pos2) {
    let sz = c.sz;
    let t = c.theme;
    c.fill(rect(origin.x, origin.y, layout.width, layout.main), t.slightly_weak);
    let n = d.safe.len().max(d.highroll.len()).max(1);
    let mut weights = vec![0.9];
    weights.extend(std::iter::repeat_n(1.0, n));
    let pad = sz.padding as f32;
    let cols = columns(layout.width - 2.0 * pad, &weights);
    let size = sz.text_size_medium as f32;
    let row_h = ((layout.main - 2.0 * sz.padding_thin as f32) / 3.0).max(size);
    let line = |ry: f32, head: String, cells: Vec<(String, bool)>| {
        let (hx, hw) = cols[0];
        c.label(&head, t.text_slightly_weak, size, false, rect(origin.x + pad + hx, ry, hw, row_h), Align::Right);
        for (i, (text, bold)) in cells.iter().enumerate() {
            let (cx, cw) = cols[i + 1];
            c.label(text, t.text_slightly_weak, size, *bold, rect(origin.x + pad + cx, ry, cw, row_h), Align::Center);
        }
    };
    let top = origin.y + sz.padding_thin as f32;
    let fossil = c.t("fossil_number", &[Arg::Int(d.fossil_x.into())]);
    line(top, fossil, (0..n).map(|i| (format!("s{}", i + 1), true)).collect());
    let coord = |p: &(i32, i32)| (format!("({}, {})", p.0, p.1), false);
    line(top + row_h, c.t("divine_safe", &[]), d.safe.iter().map(coord).collect());
    line(top + 2.0 * row_h, c.t("divine_highroll", &[]), d.highroll.iter().map(coord).collect());
}

fn structure_icon(structure: Structure) -> Icon {
    match structure {
        Structure::Stronghold => Icon::Stronghold,
        Structure::Spawn => Icon::Spawn,
        Structure::Outpost => Icon::Outpost,
        Structure::Monument => Icon::Monument,
        Structure::DeepDark => Icon::DeepDark,
        Structure::ShulkerTransport => Icon::ShulkerTransport,
        Structure::CityQuery => Icon::CityQuery,
        Structure::GeneralLocation => Icon::GeneralLocation,
    }
}

fn paint_all_advancements(c: &mut Canvas, layout: &Layout, view: &MainView, origin: Pos2) {
    let sz = c.sz;
    let t = c.theme;
    let width = layout.width;
    let size = sz.text_size_medium as f32;
    let cols = columns(width, &[0.4, 1.9, 1.7, 0.8, 0.4]);
    let header_h = aa_header_height(&sz);
    c.fill(rect(origin.x, origin.y, width, header_h), t.strong);
    c.fill(rect(origin.x, origin.y + header_h - 2.0, width, 2.0), t.divider_dark);
    for (i, key) in ["location", "nether", "angle"].iter().enumerate() {
        let (cx, cw) = cols[i + 1];
        let text = c.t(key, &[]);
        c.label(&text, t.text_header, size, true, rect(origin.x + cx, origin.y, cw, header_h - 2.0), Align::Center);
    }
    let row_h = aa_row_height(&sz);
    for (i, row) in view.aa_rows.iter().enumerate() {
        let ry = origin.y + header_h + row_h * i as f32;
        paint_aa_row(c, row, &cols, Pos2::new(origin.x, ry), width, row_h, size);
    }
}

fn paint_aa_row(c: &mut Canvas, row: &AaRowView, cols: &[(f32, f32)], origin: Pos2, width: f32, row_h: f32, size: f32) {
    let t = c.theme;
    c.fill(rect(origin.x, origin.y, width, row_h), t.slightly_weak);
    if row.structure != Structure::GeneralLocation {
        c.fill(rect(origin.x, origin.y + row_h - 1.0, width, 1.0), t.divider);
    }
    let cell = |i: usize| rect(origin.x + cols[i].0, origin.y, cols[i].1, row_h - 1.0);
    c.icon(structure_icon(row.structure), None, cell(0));
    c.label(&row.location, t.text_slightly_weak, size, false, cell(1), Align::Center);
    c.label(&row.nether, t.text_slightly_weak, size, false, cell(2), Align::Center);
    c.label(&row.angle, t.text_slightly_weak, size, false, cell(3), Align::Center);
    if row.removable {
        let action = UiAction::RemoveStructure(row.structure);
        c.flat_button(("remove-structure", row.structure as u8), cell(4), t.slightly_weak, t.exit_button_hover, action);
        c.label("-", t.text_slightly_weak, size, false, cell(4), Align::Center);
    }
}

// ---- information messages ----

fn paint_message(c: &Canvas, message: &MessageView, origin: Pos2, width: f32, height: f32) {
    let t = c.theme;
    c.fill(rect(origin.x, origin.y, width, height), t.neutral);
    c.fill(rect(origin.x, origin.y + height - 1.0, width, 1.0), t.divider);
    let icon = match message.severity {
        Severity::Info => Icon::Info,
        Severity::Warning | Severity::Error => Icon::Warning,
    };
    let icon_w = MESSAGE_ICON_SIZE + 2.0 * MESSAGE_ICON_MARGIN_X;
    c.icon(icon, None, rect(origin.x, origin.y, icon_w, height - 1.0));
    let wrap = TextWrapping { max_width: width - icon_w, ..Default::default() };
    let galley = c.galley(&message_spans(message, t.text_neutral), c.sz.text_size_small as f32, Some(wrap));
    let y = origin.y + (height - 1.0 - galley.size().y) / 2.0;
    c.painter.galley(Pos2::new(origin.x + icon_w, y), galley, Color32::WHITE);
}

// ---- buttons and throws ----

fn paint_button_panel(c: &mut Canvas, layout: &Layout, origin: Pos2) {
    let sz = c.sz;
    let t = c.theme;
    let width = layout.width;
    c.fill(rect(origin.x, origin.y, width, BUTTON_PANEL_HEIGHT), t.strong);
    c.fill(rect(origin.x, origin.y, width, 1.0), t.divider_dark);
    let medium = sz.text_size_medium as f32;
    let label = c.t("ender_eye_throws", &[]);
    let mut label_w = c.text_width(&label, medium, true).ceil() + 1.0;
    let buttons = [
        (c.t("undo", &[]), UiAction::Undo, "undo"),
        (c.t("redo", &[]), UiAction::Redo, "redo"),
        (c.t("reset", &[]), UiAction::Reset, "reset"),
    ];
    let mut button_w: Vec<f32> = buttons.iter().map(|(n, ..)| c.text_width(n, medium, false).ceil() + 16.0).collect();
    let available = width - sz.padding as f32;
    let wanted = label_w + button_w.iter().sum::<f32>();
    if wanted > available {
        let scale = available / wanted;
        label_w *= scale;
        button_w.iter_mut().for_each(|w| *w *= scale);
    }
    // GridBagLayout shares the leftover width equally between label, glue and the three buttons.
    let extra = ((available - label_w - button_w.iter().sum::<f32>()) / 5.0).trunc();
    let body = origin.y + 1.0;
    let body_h = BUTTON_PANEL_HEIGHT - 1.0;
    let label_rect = rect(origin.x + sz.padding as f32, body, label_w, body_h);
    c.label(&label, t.text_header, medium, true, label_rect, Align::Left);
    let dim = t.text_header.interpolate(t.strong, 0.3);
    let mut x = origin.x + sz.padding as f32 + label_w + extra * 2.0;
    for ((name, action, id), w) in buttons.iter().zip(&button_w) {
        let r = rect(x, body, w + extra, body_h);
        let hovered = c.flat_button(*id, r, t.strong, t.slightly_strong, *action);
        c.label(name, if hovered { t.text_header } else { dim }, medium, false, r, Align::Center);
        x += w + extra;
    }
}

fn paint_remove_button(
    c: &mut Canvas,
    id: impl std::hash::Hash + std::fmt::Debug,
    r: Rect,
    bg: Rgba,
    fg: Rgba,
    size: f32,
    action: UiAction,
) {
    let hover = c.theme.exit_button_hover;
    c.flat_button(id, r, bg, hover, action);
    c.label("-", fg, size, false, r, Align::Center);
}

fn paint_throws(c: &mut Canvas, layout: &Layout, view: &MainView, origin: Pos2) {
    let sz = c.sz;
    let t = c.theme;
    let width = layout.width;
    let row_h = layout.throw_row;
    let w = width - row_h;
    let errors = view.overlay.options.show_angle_errors;
    let part = (w / if errors { 4.0 } else { 3.0 }).trunc();
    let size = sz.text_size_small as f32;
    let mut y = origin.y;

    c.fill(rect(origin.x, y, width, row_h), t.strong);
    c.fill(rect(origin.x, y + row_h - 2.0, width, 2.0), t.divider_dark);
    let mut titles = vec!["x".to_owned(), "z".to_owned(), c.t("angle", &[])];
    if errors {
        titles.push(c.t("error", &[]));
    }
    for (i, title) in titles.iter().enumerate() {
        let r = rect(origin.x + part * i as f32, y - 1.0, part, row_h);
        c.label(title, t.text_header, size, true, r, Align::Center);
    }
    y += row_h;

    if let Some(fossil) = view.overlay.divine_fossil {
        c.fill(rect(origin.x, y, width, row_h), t.divider);
        c.fill(rect(origin.x, y + row_h - 1.0, width, 1.0), t.divider_dark);
        let text = format!("{}{}", c.t("divine", &[]), c.t("fossil_number", &[Arg::Int(fossil.into())]));
        c.label(&text, t.text_slightly_strong, size, false, rect(origin.x, y, w, row_h), Align::Center);
        let r = rect(origin.x + w, y, row_h, row_h - 1.0);
        paint_remove_button(c, "remove-fossil", r, t.divider, t.text_slightly_strong, size, UiAction::RemoveFossil);
        y += row_h;
    }

    for i in 0..layout.throw_rows {
        c.fill(rect(origin.x, y, width, row_h), t.neutral);
        c.fill(rect(origin.x, y + row_h - 1.0, width, 1.0), t.divider);
        if let Some(throw) = view.overlay.throws.get(i) {
            let geometry = ThrowGeometry { part, w, h: row_h };
            paint_throw(c, i, throw, errors, Pos2::new(origin.x, y), geometry, view);
        }
        y += row_h;
    }
}

/// The marker at the start of a throw row: click ignores the throw, right click trusts it. In verified-run mode the
/// clicks do nothing and the tooltip says why.
fn paint_trust_toggle(c: &mut Canvas, index: usize, status: ThrowStatus, r: Rect, row_hovered: bool, enabled: bool) {
    let t = c.theme;
    let size = c.sz.text_size_small as f32;
    if !enabled {
        let response = c.ui.interact(r, c.ui.scope_id().with(("trust-throw", index)), Sense::hover());
        response.on_hover_text(c.t("throw.overrides_off_in_verified_run", &[]));
        return;
    }
    let response = c.click(("trust-throw", index), r);
    let (marker, color, hint) = match status {
        ThrowStatus::Normal => ("?", t.text_neutral, None),
        ThrowStatus::Suspected => ("!", SUSPECTED_COLOR, Some("throw.suspected")),
        ThrowStatus::Ignored => ("x", t.text_neutral, Some("throw.ignored")),
        ThrowStatus::Trusted => ("*", t.positive, Some("throw.trusted")),
    };
    if status != ThrowStatus::Normal || row_hovered {
        c.label(marker, color, size, true, r, Align::Center);
    }
    if response.clicked() {
        c.actions.push(UiAction::ToggleIgnoreThrow(index));
    }
    if response.secondary_clicked() {
        c.actions.push(UiAction::ToggleTrustThrow(index));
    }
    let tooltip = match hint {
        Some(key) => format!("{}\n{}", c.t(key, &[]), c.t("throw.toggle_hint", &[])),
        None => c.t("throw.toggle_hint", &[]),
    };
    response.on_hover_text(tooltip);
}

struct ThrowGeometry {
    part: f32,
    w: f32,
    h: f32,
}

fn paint_throw(
    c: &mut Canvas,
    index: usize,
    row: &ThrowRow,
    errors: bool,
    origin: Pos2,
    g: ThrowGeometry,
    view: &MainView,
) {
    let t = c.theme;
    let ThrowGeometry { part, w, h } = g;
    let size = c.sz.text_size_small as f32;
    let cell = |x: f32, width: f32| rect(origin.x + x, origin.y, width, h);
    let ignored = row.status == ThrowStatus::Ignored;
    let text_color = if ignored { Rgba { a: t.text_neutral.a / 2, ..t.text_neutral } } else { t.text_neutral };
    c.label(&view::two_decimals(row.x), text_color, size, false, cell(0.0, part), Align::Center);
    c.label(&view::two_decimals(row.z), text_color, size, false, cell(part, part), Align::Center);
    let angle = view::two_decimals(row.angle_without_correction);
    match view::correction_text(row.correction) {
        Some((text, positive)) => {
            let unit = (part * 3.0 / 4.0).trunc();
            let dx = (part / 8.0).trunc();
            c.label(&angle, text_color, size, false, cell(2.0 * part - dx, unit), Align::Right);
            let color = if positive { t.positive } else { t.negative };
            c.label(&text, color, size, false, cell(2.0 * part + unit - dx, unit), Align::Left);
        }
        None => c.label(&angle, text_color, size, false, cell(2.0 * part, part), Align::Center),
    }
    if let (true, Some(error)) = (errors, row.error) {
        let text = view::angle_error_text(error, row.kind);
        let color = if row.status == ThrowStatus::Suspected { SUSPECTED_COLOR } else { text_color };
        c.label(&text, color, size, false, cell(3.0 * part, part), Align::Center);
    }
    if ignored {
        c.fill(rect(origin.x + part / 4.0, origin.y + (h / 2.0).trunc(), w - part / 2.0, 1.0), text_color);
    }
    if row.zoomed {
        let marker = rect(origin.x + part - h, origin.y, h, h);
        let tiny = c.sz.text_size_tiny as f32;
        c.label(oxeye_services::overlay::ZOOMED_MARKER, text_color, tiny, true, marker, Align::Center);
        let response = c.ui.interact(marker, c.ui.scope_id().with(("zoomed-throw", index)), Sense::hover());
        let sigma = format!("{:.4}", view.zoomed_sigma);
        response.on_hover_text(c.t("throw.zoomed", &[Arg::Str(sigma)]));
    }
    let row_hovered = c.ui.rect_contains_pointer(rect(origin.x, origin.y, w, h));
    let marker = rect(origin.x, origin.y, h, h - 1.0);
    paint_trust_toggle(c, index, row.status, marker, row_hovered, view.trust_overrides);
    let remove = rect(origin.x + w, origin.y, h, h - 1.0);
    let action = UiAction::RemoveThrow(index);
    paint_remove_button(c, ("remove-throw", index), remove, t.neutral, t.text_neutral, size, action);
    let dot = match row.kind {
        ThrowKind::Normal => None,
        ThrowKind::AltStd => Some(Rgba::rgb(255, 0, 0)),
        ThrowKind::Manual => Some(Rgba::rgb(0, 255, 255)),
        ThrowKind::Boat => Some(Rgba::rgb(0, 255, 0)),
    };
    if let Some(dot) = dot {
        c.fill(rect(origin.x + 2.0, origin.y + 2.0, 3.0, 3.0), dot);
    }
}
