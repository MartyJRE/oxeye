//! The main window's content as plain data, built from the model. The painting code and the OBS overlay both read
//! it, so nothing here depends on egui.

use oxeye_core::blind::BlindEvaluation;
use oxeye_core::endereye::{EnderEyeThrow, EnderEyeThrowType, ThrowTrust};
use oxeye_core::model::datastate::alladvancements::AllAdvancementsStructureType as Structure;
use oxeye_core::model::datastate::boat::BoatState;
use oxeye_core::model::datastate::result_type::ResultType;
use oxeye_core::model::information::{InformationMessageKind, InformationMessageSeverity};
use oxeye_core::model::ModelState;
use oxeye_core::preferences::{self as prefs, AngleAdjustmentDisplayType, MainViewType, Preferences};
use oxeye_services::badge::RunModeBadge;
use oxeye_services::i18n::{format, Arg, I18n};
use oxeye_services::overlay as ov;
use oxeye_services::theme::{Rgba, Theme};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The short commit of this build, or "dev" (see `build.rs`).
pub const BUILD_COMMIT: &str = env!("OXEYE_BUILD_COMMIT");
pub const APP_NAME: &str = "oxeye";

/// A run of text, optionally in its own colour (the combined certainty message has one).
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub text: String,
    pub color: Option<Rgba>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MessageView {
    pub severity: ov::Severity,
    pub segments: Vec<Segment>,
}

impl MessageView {
    pub fn plain_text(&self) -> String {
        self.segments.iter().map(|s| s.text.as_str()).collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoatView {
    /// `use_precise_angle`: the boat icons are only shown with boat measurements enabled.
    pub visible: bool,
    pub state: BoatState,
    pub mod360_visible: bool,
}

/// One structure of the all advancements panel.
#[derive(Debug, Clone, PartialEq)]
pub struct AaRowView {
    pub structure: Structure,
    pub location: String,
    pub nether: String,
    pub angle: String,
    /// A stored structure can be removed. The stronghold follows the prediction and never can.
    pub removable: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MainView {
    pub overlay: ov::OverlayView,
    pub messages: Vec<MessageView>,
    pub aa_rows: Vec<AaRowView>,
    pub boat: BoatView,
    pub can_undo: bool,
    pub can_redo: bool,
    /// The σ of throws marked as zoomed.
    pub zoomed_sigma: f64,
    /// False in verified-run mode, where clicking a throw's marker does nothing.
    pub trust_overrides: bool,
}

pub fn run_mode_badge(model: &ModelState) -> RunModeBadge {
    RunModeBadge::new(model.verified_run_mode(), VERSION, BUILD_COMMIT)
}

pub fn size_setting(size: prefs::SizeSetting) -> ov::SizeSetting {
    match size {
        prefs::SizeSetting::Small => ov::SizeSetting::Small,
        prefs::SizeSetting::Medium => ov::SizeSetting::Medium,
        prefs::SizeSetting::Large => ov::SizeSetting::Large,
    }
}

pub fn view_options(preferences: &Preferences) -> ov::ViewOptions {
    ov::ViewOptions {
        size: size_setting(preferences.size),
        detailed: preferences.view == MainViewType::Detailed,
        show_nether_coords: preferences.show_nether_coords,
        show_angle_updates: preferences.show_angle_updates,
        show_angle_errors: preferences.show_angle_errors,
        color_code_negative_coords: preferences.color_code_negative_coords,
        stronghold_display: match preferences.stronghold_display_type {
            prefs::StrongholdDisplayType::FourFour => ov::StrongholdDisplayType::FourFour,
            prefs::StrongholdDisplayType::EightEight => ov::StrongholdDisplayType::EightEight,
            prefs::StrongholdDisplayType::Chunk => ov::StrongholdDisplayType::Chunk,
        },
    }
}

fn text(i18n: &I18n, key: &str, args: &[Arg]) -> String {
    i18n.get(key, args).unwrap_or_else(|_| key.to_owned())
}

fn fmt(pattern: &str, args: &[Arg]) -> String {
    format(pattern, args).unwrap_or_default()
}

fn information_template(kind: &InformationMessageKind) -> (&'static str, Vec<Arg>) {
    match *kind {
        InformationMessageKind::WrongMcVersion => ("information.wrong_mc_version", vec![]),
        InformationMessageKind::Mismeasure => ("information.mismeasure", vec![]),
        InformationMessageKind::PortalLinking => ("information.portal_linking", vec![]),
        InformationMessageKind::TopTwoChunksAreNeighboring { nether_x, nether_z, combined_probability } => (
            "information.top_two_chunks_are_neighboring",
            vec![Arg::Int(nether_x.into()), Arg::Int(nether_z.into()), Arg::Float(combined_probability * 100.0)],
        ),
        InformationMessageKind::GoLeftOrRight { left_distance, right_distance } => (
            "information.go_left_x_block_or_right_y_blocks",
            vec![Arg::Int(left_distance.into()), Arg::Int(right_distance.into())],
        ),
        InformationMessageKind::SuspectedThrow { eye } => {
            ("information.suspected_throw", vec![Arg::Int(i64::try_from(eye).unwrap_or(i64::MAX))])
        }
    }
}

/// Java renders these messages as HTML; the only markup the translations use is a coloured `<span>`.
pub fn parse_message_markup(markup: &str) -> Vec<Segment> {
    const OPEN: &str = "<span style=\"color:#";
    let mut segments = Vec::new();
    let mut rest = markup;
    while let Some(start) = rest.find(OPEN) {
        let after = &rest[start + OPEN.len()..];
        let parsed = after.get(..6).and_then(|hex| u32::from_str_radix(hex, 16).ok()).and_then(|rgb| {
            let body = after[6..].strip_prefix(";\">")?;
            let (inner, tail) = body.split_once("</span>")?;
            Some((Rgba::from_rgb_int(rgb), inner, tail))
        });
        let Some((color, inner, tail)) = parsed else { break };
        if start > 0 {
            segments.push(Segment { text: rest[..start].to_owned(), color: None });
        }
        segments.push(Segment { text: inner.to_owned(), color: Some(color) });
        rest = tail;
    }
    if !rest.is_empty() || segments.is_empty() {
        segments.push(Segment { text: rest.to_owned(), color: None });
    }
    segments
}

pub fn message_views(model: &ModelState, i18n: &I18n) -> Vec<MessageView> {
    model
        .information_messages()
        .map(|message| {
            let (key, args) = information_template(&message.kind);
            MessageView {
                severity: match message.severity {
                    InformationMessageSeverity::Info => ov::Severity::Info,
                    InformationMessageSeverity::Warning => ov::Severity::Warning,
                    InformationMessageSeverity::Error => ov::Severity::Error,
                },
                segments: parse_message_markup(&text(i18n, key, &args)),
            }
        })
        .collect()
}

fn throw_kind(kind: EnderEyeThrowType) -> ov::ThrowKind {
    match kind {
        EnderEyeThrowType::Normal => ov::ThrowKind::Normal,
        EnderEyeThrowType::NormalWithAltStd => ov::ThrowKind::AltStd,
        EnderEyeThrowType::Manual => ov::ThrowKind::Manual,
        EnderEyeThrowType::Boat => ov::ThrowKind::Boat,
    }
}

/// In verified-run mode the calculator ignores overrides, so none is shown.
fn throw_status(throw: &EnderEyeThrow, suspected: bool, verified_run_mode: bool) -> ov::ThrowStatus {
    if verified_run_mode {
        return if suspected { ov::ThrowStatus::Suspected } else { ov::ThrowStatus::Normal };
    }
    match throw.trust {
        ThrowTrust::Ignored => ov::ThrowStatus::Ignored,
        ThrowTrust::Trusted => ov::ThrowStatus::Trusted,
        ThrowTrust::Auto if suspected => ov::ThrowStatus::Suspected,
        ThrowTrust::Auto => ov::ThrowStatus::Normal,
    }
}

fn throw_rows(model: &ModelState) -> Vec<ov::ThrowRow> {
    let top = model.top_prediction();
    let suspected = model.calculator_result().map(|r| r.suspected_throws()).unwrap_or_default();
    let display_increments =
        model.preferences().angle_adjustment_display_type == AngleAdjustmentDisplayType::Increments;
    let zoomed_sigma_used = model.environment_state().standard_deviation_settings.zoomed_std.is_some();
    model
        .throws()
        .iter()
        .enumerate()
        .map(|(i, t)| ov::ThrowRow {
            x: t.x,
            z: t.z,
            angle_without_correction: t.horizontal_angle_without_correction,
            correction: if display_increments && t.correction_half_steps != 0 {
                ov::Correction::HalfIncrements(2 * t.correction_increments + t.correction_half_steps)
            } else if display_increments {
                ov::Correction::Increments(t.correction_increments)
            } else {
                ov::Correction::Degrees(t.correction)
            },
            error: top.map(|p| p.angle_error(t)),
            kind: throw_kind(t.throw_type),
            status: throw_status(t, suspected.contains(&i), model.verified_run_mode()),
            zoomed: zoomed_sigma_used && t.zoomed && t.throw_type == EnderEyeThrowType::Normal,
        })
        .collect()
}

fn blind_evaluation_is_excellent(evaluation: BlindEvaluation) -> bool {
    evaluation == BlindEvaluation::Excellent
}

fn main_content(model: &ModelState, aa_rows: &[AaRowView], i18n: &I18n) -> ov::MainContent {
    match model.result_type() {
        ResultType::None => ov::MainContent::Idle,
        ResultType::Failed => ov::MainContent::Failed {
            too_far: model.failure_reason() == Some(oxeye_core::calculator::FailureReason::TooFar),
        },
        ResultType::Triangulation => {
            let player = model.player_position();
            let predictions = model.calculator_result().map(|r| r.top_predictions()).unwrap_or_default();
            ov::MainContent::Triangulation(
                predictions
                    .iter()
                    .map(|p| {
                        let info = player.map(|player| p.structure_information(player));
                        ov::PredictionView {
                            chunk_x: p.chunk.x,
                            chunk_z: p.chunk.z,
                            weight: p.chunk.weight,
                            overworld_distance: info.map_or(0, |i| i.overworld_distance),
                            player_in_nether: info.is_some_and(|i| i.player_is_in_nether),
                            travel_angle: info.map_or(0.0, |i| i.travel_angle),
                            travel_angle_diff: info.map_or(0.0, |i| i.travel_angle_difference),
                        }
                    })
                    .collect(),
            )
        }
        ResultType::Blind => match model.blind_result() {
            Some(b) => {
                let (value, key) = b.evaluation.value_and_key();
                ov::MainContent::Blind(ov::BlindView {
                    x: b.x,
                    z: b.z,
                    evaluation_key: key.to_owned(),
                    evaluation_value: value,
                    excellent: blind_evaluation_is_excellent(b.evaluation),
                    highroll_threshold: b.highroll_threshold,
                    highroll_probability: b.highroll_probability,
                    optimal_highroll_probability: b.opt_highroll_prob,
                    improve_direction: b.improve_direction,
                    improve_distance: b.improve_distance,
                })
            }
            None => ov::MainContent::Idle,
        },
        ResultType::Divine => match model.divine_result() {
            Some(d) => ov::MainContent::Divine(ov::DivineView {
                fossil_x: d.fossil.x,
                safe: d.safe.iter().map(|c| (c.x, c.z)).collect(),
                highroll: d.highroll.iter().map(|c| (c.x, c.z)).collect(),
            }),
            None => ov::MainContent::Idle,
        },
        ResultType::AllAdvancements => ov::MainContent::AllAdvancements(
            aa_rows
                .iter()
                .map(|row| ov::AllAdvancementsRow {
                    name: structure_name(i18n, row.structure),
                    cells: vec![row.location.clone(), row.nether.clone(), row.angle.clone()],
                })
                .collect(),
        ),
    }
}

/// No translation exists (Java shows an icon), so the overlay gets the English name.
fn structure_name(_i18n: &I18n, structure: Structure) -> String {
    match structure {
        Structure::Spawn => "Spawn",
        Structure::Outpost => "Outpost",
        Structure::Monument => "Monument",
        Structure::Stronghold => "Stronghold",
        Structure::DeepDark => "Deep dark",
        Structure::CityQuery => "City query",
        Structure::ShulkerTransport => "Shulker transport",
        Structure::GeneralLocation => "General location",
    }
    .to_owned()
}

pub fn aa_structures(one_dot_twenty_plus: bool) -> Vec<Structure> {
    let mut structures = vec![Structure::Stronghold, Structure::Spawn, Structure::Outpost, Structure::Monument];
    if one_dot_twenty_plus {
        structures.extend([
            Structure::DeepDark,
            Structure::ShulkerTransport,
            Structure::CityQuery,
            Structure::GeneralLocation,
        ]);
    }
    structures
}

fn shows_nether(structure: Structure) -> bool {
    !matches!(structure, Structure::ShulkerTransport | Structure::CityQuery | Structure::GeneralLocation)
}

pub fn aa_rows(model: &ModelState) -> Vec<AaRowView> {
    aa_structures(model.preferences().one_dot_twenty_plus_aa)
        .into_iter()
        .map(|structure| {
            let position = model.all_advancements_position(structure);
            let info = model.all_advancements_structure_information(structure);
            let (location, nether, angle) = match (position, info) {
                (Some(p), Some(info)) => (
                    fmt("(%.0f, %.0f)", &[Arg::Float(p.x), Arg::Float(p.z)]),
                    if shows_nether(structure) {
                        fmt("(%.0f, %.0f)", &[Arg::Float(p.x / 8.0), Arg::Float(p.z / 8.0)])
                    } else {
                        String::new()
                    },
                    fmt("%.1f", &[Arg::Float(info.travel_angle)]),
                ),
                _ => Default::default(),
            };
            AaRowView {
                structure,
                location,
                nether,
                angle,
                removable: structure != Structure::Stronghold && position.is_some(),
            }
        })
        .collect()
}

pub fn boat_view(model: &ModelState) -> BoatView {
    let visible = model.preferences().use_precise_angle;
    BoatView {
        visible,
        state: model.boat_data_state().boat_state(),
        mod360_visible: visible && model.boat_data_state().reducing_modulo_360(),
    }
}

/// The inputs besides the model that the content depends on.
pub struct ViewContext<'a> {
    pub i18n: &'a I18n,
    pub theme: &'a Theme,
}

pub fn build_view(model: &ModelState, context: &ViewContext) -> MainView {
    let i18n = context.i18n;
    let preferences = model.preferences();
    let aa_rows = aa_rows(model);
    let messages = message_views(model, i18n);
    let overlay = ov::OverlayView {
        theme: context.theme.clone(),
        options: view_options(preferences),
        title: APP_NAME.to_owned(),
        version_text: format!("v{VERSION}"),
        locked: model.locked(),
        main: main_content(model, &aa_rows, i18n),
        messages: messages
            .iter()
            .map(|m| ov::InformationMessage { severity: m.severity, message: m.plain_text() })
            .collect(),
        throws: throw_rows(model),
        divine_fossil: model.fossil().map(|f| f.x),
        badge: run_mode_badge(model),
    };
    MainView {
        overlay,
        messages,
        aa_rows,
        boat: boat_view(model),
        can_undo: model.can_undo(),
        can_redo: model.can_redo(),
        zoomed_sigma: f64::from(model.effective_preferences().sigma_zoomed),
        trust_overrides: oxeye_core::model::input::ButtonInputHandler::trust_overrides_available(model),
    }
}

/// Number of significant detailed rows Java reserves.
pub const DETAILED_ROWS: usize = 5;

/// `ChunkPrediction` display coordinates for the chosen stronghold display type.
pub fn display_coords(options: &ov::ViewOptions, p: &ov::PredictionView) -> (i32, i32) {
    match options.stronghold_display {
        ov::StrongholdDisplayType::FourFour => (16 * p.chunk_x + 4, 16 * p.chunk_z + 4),
        ov::StrongholdDisplayType::EightEight => (16 * p.chunk_x + 8, 16 * p.chunk_z + 8),
        ov::StrongholdDisplayType::Chunk => (p.chunk_x, p.chunk_z),
    }
}

pub fn certainty_text(weight: f64) -> String {
    fmt("%.1f%%", &[Arg::Float(weight * 100.0)])
}

pub fn angle_diff_text(diff: f64) -> String {
    let arrow = if diff > 0.0 { "->" } else { "<-" };
    fmt(" (%s %.1f)", &[Arg::Str(arrow.to_owned()), Arg::Float(diff.abs())])
}

pub fn two_decimals(value: f64) -> String {
    fmt("%.2f", &[Arg::Float(value)])
}

/// The correction text next to a throw's angle and whether it is positive; `None` when there is no correction.
pub fn correction_text(correction: ov::Correction) -> Option<(String, bool)> {
    match correction {
        ov::Correction::None | ov::Correction::Increments(0) => None,
        ov::Correction::Increments(n) => Some((format!("{n:+}"), n > 0)),
        ov::Correction::HalfIncrements(0) => None,
        ov::Correction::HalfIncrements(halves) => Some((format!("{:+.1}", f64::from(halves) / 2.0), halves > 0)),
        ov::Correction::Degrees(d) if d.abs() < 1e-7 => None,
        ov::Correction::Degrees(d) => {
            let two = two_decimals(d);
            let pattern = if (two.parse::<f64>().unwrap_or(f64::NAN) - d).abs() < 1e-7 { "%+.2f" } else { "%+.3f" };
            Some((fmt(pattern, &[Arg::Float(d)]), d > 0.0))
        }
    }
}

pub fn angle_error_text(error: f64, kind: ov::ThrowKind) -> String {
    fmt(if kind == ov::ThrowKind::Boat { "%.4f" } else { "%.3f" }, &[Arg::Float(error)])
}

#[cfg(test)]
mod tests;
