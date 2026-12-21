//! What the overlay shows, as plain data. The app fills this from its domain model; the renderer never
//! looks at anything else. Text that Java formats with `I18n` or `String.format` is formatted by the
//! renderer from the numbers given here, so the app does not need to know the layout rules.

use crate::badge::RunModeBadge;
use crate::theme::{Rgba, Theme};

/// `SizePreference`: the window scale. All values are pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizePreference {
    pub text_size_title_large: i32,
    pub text_size_title_small: i32,
    pub text_size_medium: i32,
    pub text_size_small: i32,
    pub text_size_tiny: i32,
    pub padding: i32,
    pub padding_thin: i32,
    pub padding_title: i32,
    pub width: i32,
    pub angle_column_width: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeSetting {
    Small,
    Medium,
    Large,
}

impl SizeSetting {
    pub fn preference(self) -> SizePreference {
        match self {
            SizeSetting::Small => SizePreference {
                text_size_title_large: 15,
                text_size_title_small: 12,
                text_size_medium: 14,
                text_size_small: 12,
                text_size_tiny: 9,
                padding: 6,
                padding_thin: 2,
                padding_title: 6,
                width: 320,
                angle_column_width: 100,
            },
            SizeSetting::Medium => SizePreference {
                text_size_medium: 16,
                text_size_small: 14,
                text_size_tiny: 11,
                padding: 7,
                width: 380,
                angle_column_width: 110,
                ..SizeSetting::Small.preference()
            },
            SizeSetting::Large => SizePreference {
                text_size_medium: 24,
                text_size_small: 21,
                text_size_tiny: 18,
                padding: 9,
                padding_thin: 3,
                width: 570,
                angle_column_width: 160,
                ..SizeSetting::Small.preference()
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrongholdDisplayType {
    FourFour,
    EightEight,
    Chunk,
}

/// The preferences that change what the window looks like.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewOptions {
    pub size: SizeSetting,
    /// The detailed (table) view instead of the basic one.
    pub detailed: bool,
    pub show_nether_coords: bool,
    /// The "direction to stronghold" column/line.
    pub show_angle_updates: bool,
    pub show_angle_errors: bool,
    pub color_code_negative_coords: bool,
    pub stronghold_display: StrongholdDisplayType,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            size: SizeSetting::Small,
            detailed: true,
            show_nether_coords: true,
            show_angle_updates: true,
            show_angle_errors: false,
            color_code_negative_coords: false,
            stronghold_display: StrongholdDisplayType::FourFour,
        }
    }
}

/// A stronghold chunk candidate together with where the player is relative to it.
#[derive(Debug, Clone, PartialEq)]
pub struct PredictionView {
    pub chunk_x: i32,
    pub chunk_z: i32,
    /// Posterior probability, 0..=1.
    pub weight: f64,
    /// Blocks from the player to the (4, 4) position, measured in the overworld.
    pub overworld_distance: i32,
    pub player_in_nether: bool,
    /// Heading to the stronghold in degrees.
    pub travel_angle: f64,
    /// Degrees to turn from the current facing, in -180..=180; positive is right.
    pub travel_angle_diff: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlindView {
    pub x: f64,
    pub z: f64,
    /// Key of the translated evaluation, e.g. `blind_excellent`.
    pub evaluation_key: String,
    /// 0..=1, colours the evaluation text.
    pub evaluation_value: f32,
    pub excellent: bool,
    pub highroll_threshold: f64,
    pub highroll_probability: f64,
    pub optimal_highroll_probability: f64,
    /// Radians.
    pub improve_direction: f64,
    pub improve_distance: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DivineView {
    pub fossil_x: i32,
    pub safe: Vec<(i32, i32)>,
    pub highroll: Vec<(i32, i32)>,
}

/// One line of the all-advancements list: a structure name and its already formatted columns
/// (location, nether location, angle, in that order).
#[derive(Debug, Clone, PartialEq)]
pub struct AllAdvancementsRow {
    pub name: String,
    pub cells: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MainContent {
    /// Nothing measured yet (`ResultType.NONE`): the overlay is empty.
    Idle,
    /// Triangulation failed (`ResultType.FAILED`); `too_far` when the first throw is too far from any stronghold
    /// rather than misread.
    Failed {
        too_far: bool,
    },
    /// Best first; the detailed view shows five.
    Triangulation(Vec<PredictionView>),
    Blind(BlindView),
    Divine(DivineView),
    AllAdvancements(Vec<AllAdvancementsRow>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrowKind {
    Normal,
    /// Alternative standard deviation (red dot).
    AltStd,
    /// Manual input (cyan dot).
    Manual,
    /// Boat-calibrated (green dot).
    Boat,
}

/// Marker of a throw the robust model down-weighted.
pub const SUSPECTED_COLOR: Rgba = Rgba::rgb(255, 165, 0);

/// How the calculator treats a throw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThrowStatus {
    #[default]
    Normal,
    /// The robust model thinks the throw is botched and down-weighted it.
    Suspected,
    /// The player left it out of the calculation.
    Ignored,
    /// The player marked it as never botched.
    Trusted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Correction {
    None,
    Increments(i32),
    /// Increments including half steps, counted in halves.
    HalfIncrements(i32),
    Degrees(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThrowRow {
    pub x: f64,
    pub z: f64,
    pub angle_without_correction: f64,
    pub correction: Correction,
    /// Angle error against the best prediction; `None` while there is no prediction.
    pub error: Option<f64>,
    pub kind: ThrowKind,
    pub status: ThrowStatus,
    /// Measured in a tall game view and calculated with the zoomed σ.
    pub zoomed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InformationMessage {
    pub severity: Severity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverlayView {
    pub theme: Theme,
    pub options: ViewOptions,
    /// The localised window title (`I18n.get("title")`).
    pub title: String,
    /// `"v" + version`.
    pub version_text: String,
    pub locked: bool,
    pub main: MainContent,
    pub messages: Vec<InformationMessage>,
    pub throws: Vec<ThrowRow>,
    /// Fossil number while divine mode has a fossil set (adds a row above the throws).
    pub divine_fossil: Option<i32>,
    /// Drawn below the window on every image, including the blank ones.
    pub badge: RunModeBadge,
}

impl OverlayView {
    pub fn is_idle(&self) -> bool {
        self.main == MainContent::Idle
    }
}
