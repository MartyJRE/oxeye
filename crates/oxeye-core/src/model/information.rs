//! Port of `model.information`: warnings and hints derived from the calculator result. Message order matters
//! (Java removes and re-adds a provider's message when it changes), so [`InformationMessageList`] mimics that.

use crate::math;
use serde::{Deserialize, Serialize};

use crate::calculator::CalculatorResult;
use crate::endereye::EnderEyeThrow;
use crate::model::datastate::result_type::ResultType;
use crate::position::{OverworldPosition, Position};
use crate::preferences::Preferences;
use crate::settings::StandardDeviationSettings;
use crate::stronghold::Chunk;
use crate::util::{get_phi, get_x, get_z};
use crate::version::McVersion;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum InformationMessageSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InformationMessageType {
    McVersion,
    Mismeasure,
    PortalLinking,
    CombinedCertainty,
    NextThrowDirection,
    SuspectedThrow,
}

/// The message with its parameters, so the UI can localize it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InformationMessageKind {
    WrongMcVersion,
    Mismeasure,
    PortalLinking,
    TopTwoChunksAreNeighboring {
        nether_x: i32,
        nether_z: i32,
        combined_probability: f64,
    },
    GoLeftOrRight {
        left_distance: i32,
        right_distance: i32,
    },
    /// `eye` counts from 1 in the throw list.
    SuspectedThrow {
        eye: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InformationMessage {
    pub severity: InformationMessageSeverity,
    pub message_type: InformationMessageType,
    pub kind: InformationMessageKind,
}

impl InformationMessage {
    /// The English text (`I18n.properties`), including the HTML span of the combined certainty message.
    pub fn message(&self) -> String {
        match self.kind {
            InformationMessageKind::WrongMcVersion => {
                "Detected wrong Minecraft version, make sure the correct version is chosen in the settings.".into()
            }
            InformationMessageKind::Mismeasure => {
                "Detected unusually large errors, you probably mismeasured or your standard deviation is too low.".into()
            }
            InformationMessageKind::PortalLinking => {
                "You might not be able to nether travel into the stronghold due to portal linking.".into()
            }
            InformationMessageKind::TopTwoChunksAreNeighboring { nether_x, nether_z, combined_probability } => format!(
                "Nether coords ({nether_x}, {nether_z}) have <span style=\"color:#00CE29;\">{}%</span> chance to hit the stronghold (it is between the top 2 offsets).",
                format_fixed(combined_probability * 100.0, 1)
            ),
            InformationMessageKind::GoLeftOrRight { left_distance, right_distance } => format!(
                "Go left {left_distance} blocks, or right {right_distance} blocks, for ~95% certainty after next measurement."
            ),
            InformationMessageKind::SuspectedThrow { eye } => {
                format!("Eye {eye} looks off, likely moved, and was down-weighted.")
            }
        }
    }
}

/// `String.format("%.{decimals}f")`, which rounds the shortest decimal representation half up.
pub fn format_fixed(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return if value.is_nan() {
            "NaN".into()
        } else if value > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    let negative = value.is_sign_negative();
    // Shortest round-trip digits as d.ddd...e<exp>
    let sci = format!("{:e}", value.abs());
    let (mantissa, exponent) = sci.split_once('e').unwrap();
    let exponent: i32 = exponent.parse().unwrap();
    let digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
    // value = 0.d1d2d3... * 10^(exponent + 1)
    let point = exponent + 1;
    let keep = point + decimals as i32;
    let mut kept: Vec<u8> = Vec::new();
    let mut round_up = false;
    if keep < 0 {
        // Everything is below the last printed digit.
    } else {
        for (i, d) in digits.iter().enumerate() {
            if (i as i32) < keep {
                kept.push(*d);
            } else if i as i32 == keep {
                round_up = *d >= 5;
            }
        }
        while (kept.len() as i32) < keep {
            kept.push(0);
        }
    }
    let mut point = point;
    if round_up {
        let mut i = kept.len();
        loop {
            if i == 0 {
                kept.insert(0, 1);
                point += 1;
                break;
            }
            i -= 1;
            if kept[i] == 9 {
                kept[i] = 0;
            } else {
                kept[i] += 1;
                break;
            }
        }
    }
    let mut int_part = String::new();
    let mut frac_part = String::new();
    for i in 0..(point.max(0) as usize) {
        int_part.push((b'0' + kept.get(i).copied().unwrap_or(0)) as char);
    }
    if int_part.is_empty() {
        int_part.push('0');
    }
    for j in 0..decimals {
        let index = point + j as i32;
        let digit = if index < 0 { 0 } else { kept.get(index as usize).copied().unwrap_or(0) };
        frac_part.push((b'0' + digit) as char);
    }
    let sign = if negative { "-" } else { "" };
    if decimals == 0 {
        format!("{sign}{int_part}")
    } else {
        format!("{sign}{int_part}.{frac_part}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InformationProvider {
    McVersionWarning,
    MismeasureWarning,
    PortalLinkingWarning,
    CombinedCertainty,
    NextThrowDirection,
    SuspectedThrow,
}

impl InformationProvider {
    fn index(self) -> usize {
        self as usize
    }

    /// Java's warning providers cache one message object, so setting it again is not a change.
    fn caches_message(self) -> bool {
        matches!(
            self,
            InformationProvider::McVersionWarning
                | InformationProvider::MismeasureWarning
                | InformationProvider::PortalLinkingWarning
        )
    }
}

/// Everything the providers read.
pub struct InformationContext<'a> {
    pub throws: &'a [EnderEyeThrow],
    pub calculator_result: Option<&'a CalculatorResult>,
    pub result_type: ResultType,
    pub standard_deviation_settings: &'a StandardDeviationSettings,
    pub preferences: &'a Preferences,
    pub active_instance_mc_version: Option<McVersion>,
}

/// `InformationMessageList` together with the five providers, in the order the GUI registers them.
#[derive(Debug, Clone, Default)]
pub struct InformationMessageList {
    current: [Option<InformationMessage>; 6],
    list: Vec<(InformationProvider, InformationMessage)>,
}

impl InformationMessageList {
    pub fn new() -> Self {
        Self::default()
    }

    /// The visible messages, oldest change first.
    pub fn messages(&self) -> impl Iterator<Item = &InformationMessage> {
        self.list.iter().map(|(_, m)| m)
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// `calculatorResult` changed (external event).
    pub fn on_calculator_result_changed(&mut self, ctx: &InformationContext) {
        use InformationProvider::*;
        for provider in [MismeasureWarning, PortalLinkingWarning, CombinedCertainty, NextThrowDirection, SuspectedThrow]
        {
            self.raise(provider, ctx);
        }
    }

    /// `resultType` changed (external event).
    pub fn on_result_type_changed(&mut self, ctx: &InformationContext) {
        self.on_calculator_result_changed(ctx);
    }

    /// `standardDeviationSettings` changed (external event).
    pub fn on_standard_deviation_settings_changed(&mut self, ctx: &InformationContext) {
        self.raise(InformationProvider::MismeasureWarning, ctx);
        self.raise(InformationProvider::NextThrowDirection, ctx);
    }

    pub fn raise(&mut self, provider: InformationProvider, ctx: &InformationContext) {
        let disabled_by_preference = match provider {
            InformationProvider::McVersionWarning => false,
            InformationProvider::MismeasureWarning => !ctx.preferences.information_mismeasure_enabled,
            InformationProvider::PortalLinkingWarning => !ctx.preferences.information_portal_linking_enabled,
            InformationProvider::CombinedCertainty => !ctx.preferences.information_combined_certainty_enabled,
            InformationProvider::NextThrowDirection => !ctx.preferences.information_direction_help_enabled,
            InformationProvider::SuspectedThrow => false,
        };
        let message = if disabled_by_preference { None } else { compute_message(provider, ctx) };
        self.set(provider, message);
    }

    pub fn raise_all(&mut self, ctx: &InformationContext) {
        use InformationProvider::*;
        for provider in [
            McVersionWarning,
            MismeasureWarning,
            PortalLinkingWarning,
            CombinedCertainty,
            NextThrowDirection,
            SuspectedThrow,
        ] {
            self.raise(provider, ctx);
        }
    }

    fn set(&mut self, provider: InformationProvider, message: Option<InformationMessage>) {
        let old = self.current[provider.index()];
        let unchanged = match (old, message) {
            (None, None) => true,
            (Some(_), Some(_)) => provider.caches_message(),
            _ => false,
        };
        if unchanged {
            return;
        }
        self.list.retain(|(p, _)| *p != provider);
        if let Some(message) = message {
            self.list.push((provider, message));
        }
        self.current[provider.index()] = message;
    }
}

fn compute_message(provider: InformationProvider, ctx: &InformationContext) -> Option<InformationMessage> {
    match provider {
        InformationProvider::McVersionWarning => mc_version_warning(ctx),
        InformationProvider::MismeasureWarning => mismeasure_warning(ctx),
        InformationProvider::PortalLinkingWarning => portal_linking_warning(ctx),
        InformationProvider::CombinedCertainty => combined_certainty(ctx),
        InformationProvider::NextThrowDirection => next_throw_direction(ctx),
        InformationProvider::SuspectedThrow => suspected_throw(ctx),
    }
}

fn suspected_throw(ctx: &InformationContext) -> Option<InformationMessage> {
    let result = successful_triangulation(ctx)?;
    let outliers = result.throw_outliers();
    let worst = result.suspected_throws().into_iter().max_by(|&a, &b| {
        let p = |i: usize| outliers[i].map_or(0.0, |o| o.overall);
        p(a).total_cmp(&p(b))
    })?;
    Some(InformationMessage {
        severity: InformationMessageSeverity::Info,
        message_type: InformationMessageType::SuspectedThrow,
        kind: InformationMessageKind::SuspectedThrow { eye: worst + 1 },
    })
}

fn mc_version_warning(ctx: &InformationContext) -> Option<InformationMessage> {
    let instance_version = ctx.active_instance_mc_version?;
    (instance_version != ctx.preferences.mc_version).then_some(InformationMessage {
        severity: InformationMessageSeverity::Warning,
        message_type: InformationMessageType::McVersion,
        kind: InformationMessageKind::WrongMcVersion,
    })
}

fn successful_triangulation<'a>(ctx: &'a InformationContext) -> Option<&'a CalculatorResult> {
    if ctx.result_type != ResultType::Triangulation {
        return None;
    }
    ctx.calculator_result.filter(|r| r.success())
}

fn mismeasure_warning(ctx: &InformationContext) -> Option<InformationMessage> {
    let result = successful_triangulation(ctx)?;
    let best_prediction = result.best_prediction();
    let mut likelihood = 1.0;
    let mut expected_likelihood = 1.0;
    let suspected = result.suspected_throws();
    for (i, t) in ctx.throws.iter().enumerate() {
        if t.is_ignored() || suspected.contains(&i) {
            continue;
        }
        let error = best_prediction.angle_error(t);
        let sigma = t.standard_deviation(ctx.standard_deviation_settings);
        likelihood *= math::exp(-0.5 * (error / sigma) * (error / sigma));
        expected_likelihood *= 1.0 / 2f64.sqrt();
    }
    ((likelihood / expected_likelihood) < 0.01).then_some(InformationMessage {
        severity: InformationMessageSeverity::Warning,
        message_type: InformationMessageType::Mismeasure,
        kind: InformationMessageKind::Mismeasure,
    })
}

fn portal_linking_warning(ctx: &InformationContext) -> Option<InformationMessage> {
    let result = successful_triangulation(ctx)?;
    let t = ctx.throws.first()?;
    let approximate_portal_nether_x = t.x_in_overworld() / 8.0;
    let approximate_portal_nether_z = t.z_in_overworld() / 8.0;
    let best_prediction = result.best_prediction();
    let max_axis_distance = f64::max(
        (approximate_portal_nether_x - (best_prediction.x_in_nether() + 0.5)).abs(),
        (approximate_portal_nether_z - (best_prediction.z_in_nether() + 0.5)).abs(),
    );
    // Portals 22 blocks apart do not link, but the blind portal's exact location is unknown, so one chunk of margin.
    (max_axis_distance < 24.0).then_some(InformationMessage {
        severity: InformationMessageSeverity::Warning,
        message_type: InformationMessageType::PortalLinking,
        kind: InformationMessageKind::PortalLinking,
    })
}

fn combined_certainty(ctx: &InformationContext) -> Option<InformationMessage> {
    if ctx.result_type != ResultType::Triangulation {
        return None;
    }
    let result = ctx.calculator_result.filter(|r| r.success())?;
    let predictions = result.top_chunks();
    if predictions.len() < 2 {
        return None;
    }
    let (chunk0, chunk1) = (predictions[0], predictions[1]);
    if chunk0.weight > 0.95 || !chunk0.is_neighboring(&chunk1) || chunk0.weight + chunk1.weight <= 0.80 {
        return None;
    }
    Some(InformationMessage {
        severity: InformationMessageSeverity::Info,
        message_type: InformationMessageType::CombinedCertainty,
        kind: InformationMessageKind::TopTwoChunksAreNeighboring {
            nether_x: (chunk0.nether_x() + chunk1.nether_x()) / 2,
            nether_z: (chunk0.nether_z() + chunk1.nether_z()) / 2,
            combined_probability: chunk0.weight + chunk1.weight,
        },
    })
}

fn next_throw_direction(ctx: &InformationContext) -> Option<InformationMessage> {
    let result = successful_triangulation(ctx)?;
    let last_throw = ctx.throws.last()?;
    let best_certainty = result.best_prediction().chunk.weight;
    if !(0.05 < best_certainty && best_certainty < 0.95) {
        return None;
    }
    let mut predictions: Vec<Chunk> = Vec::new();
    let mut cumulative_probability = 0.0;
    for predicted_chunk in result.top_chunks() {
        if cumulative_probability > 0.99 {
            break;
        }
        cumulative_probability += predicted_chunk.weight;
        predictions.push(*predicted_chunk);
    }
    use crate::position::OverworldRay;
    let phi_right = (last_throw.horizontal_angle() + 90.0) * std::f64::consts::PI / 180.0;
    let phi_left = (last_throw.horizontal_angle() - 90.0) * std::f64::consts::PI / 180.0;
    let std = ctx.standard_deviation_settings;
    let right_distance =
        sideways_distance_for_99_percent_lowest_possible_certainty(&predictions, last_throw, phi_right, std).ceil()
            as i32;
    let left_distance =
        sideways_distance_for_99_percent_lowest_possible_certainty(&predictions, last_throw, phi_left, std).ceil()
            as i32;
    Some(InformationMessage {
        severity: InformationMessageSeverity::Info,
        message_type: InformationMessageType::NextThrowDirection,
        kind: InformationMessageKind::GoLeftOrRight { left_distance, right_distance },
    })
}

fn sideways_distance_for_99_percent_lowest_possible_certainty(
    predictions: &[Chunk],
    last_throw: &EnderEyeThrow,
    phi_sideways: f64,
    std: &StandardDeviationSettings,
) -> f64 {
    let mut expected_top_certainty = 0.0;
    let mut sideways_distance = 0.0;
    let mut sideways_distance_increment = 5.0;
    let mut binary_searching = false;
    let mut iteration = 0;
    while sideways_distance_increment > 0.1 {
        sideways_distance += sideways_distance_increment * if expected_top_certainty > 0.95 { -1.0 } else { 1.0 };
        let new_position = Position {
            x: last_throw.x_in_overworld() + get_x(sideways_distance, phi_sideways),
            z: last_throw.z_in_overworld() + get_z(sideways_distance, phi_sideways),
        };
        expected_top_certainty = expected_top_certainty_after_throw(
            predictions,
            new_position,
            last_throw.expected_standard_deviation_for_next_throw(std),
        );
        if expected_top_certainty > 0.95 {
            binary_searching = true;
        }
        if binary_searching {
            sideways_distance_increment *= 0.5;
        }
        iteration += 1;
        if iteration > 1000 {
            return sideways_distance;
        }
    }
    sideways_distance
}

fn expected_top_certainty_after_throw(predictions: &[Chunk], last_throw: Position, standard_deviation: f64) -> f64 {
    let mut expected_certainty_after_throw = 0.0;
    let mut total_original_certainty = 0.0;
    for (i, assumed_stronghold_chunk) in predictions.iter().enumerate() {
        let phi_to_stronghold = get_phi(
            f64::from(assumed_stronghold_chunk.eight_eight_x()) - last_throw.x,
            f64::from(assumed_stronghold_chunk.eight_eight_z()) - last_throw.z,
        );
        let mut certainty_that_prediction_hits_stronghold = 0.0;
        let mut total_certainty_after_second_throw = 0.0;
        for (j, other_chunk) in predictions.iter().enumerate() {
            if i == j {
                // 0.9 = approximate expected likelihood: without it the chunk assumed to contain the
                // stronghold would get a measurement error of exactly 0, which is not realistic.
                total_certainty_after_second_throw += assumed_stronghold_chunk.weight * 0.9;
                certainty_that_prediction_hits_stronghold += assumed_stronghold_chunk.weight * 0.9;
                continue;
            }
            let phi_to_prediction = get_phi(
                f64::from(other_chunk.eight_eight_x()) - last_throw.x,
                f64::from(other_chunk.eight_eight_z()) - last_throw.z,
            );
            let error_likelihood = measurement_error_pdf(phi_to_prediction - phi_to_stronghold, standard_deviation);
            total_certainty_after_second_throw += other_chunk.weight * error_likelihood;
            if assumed_stronghold_chunk.is_neighboring(other_chunk) {
                certainty_that_prediction_hits_stronghold += other_chunk.weight * error_likelihood;
            }
        }
        let new_certainty_for_real_stronghold =
            certainty_that_prediction_hits_stronghold / total_certainty_after_second_throw;
        expected_certainty_after_throw += new_certainty_for_real_stronghold * assumed_stronghold_chunk.weight;
        total_original_certainty += assumed_stronghold_chunk.weight;
    }
    expected_certainty_after_throw / total_original_certainty
}

fn measurement_error_pdf(error_in_radians: f64, sigma: f64) -> f64 {
    let error = error_in_radians * 180.0 / std::f64::consts::PI;
    math::exp(-error * error / (2.0 * sigma * sigma))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_fixed_rounds_half_up_like_java() {
        assert_eq!(format_fixed(81.25, 1), "81.3");
        assert_eq!(format_fixed(100.0, 1), "100.0");
        assert_eq!(format_fixed(99.96, 1), "100.0");
        assert_eq!(format_fixed(0.04, 1), "0.0");
        assert_eq!(format_fixed(0.05, 1), "0.1");
        assert_eq!(format_fixed(12.0, 0), "12");
        assert_eq!(format_fixed(-0.04, 1), "-0.0");
        assert_eq!(format_fixed(1234.5678, 2), "1234.57");
    }
}
