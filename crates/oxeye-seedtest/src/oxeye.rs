//! oxeye on the same clipboard text the Java runner gets: F3+C parsed by `oxeye-input`, default preferences except
//! sigma, version and stronghold model.

use oxeye_core::calculator::Calculator;
use oxeye_core::divine::DivineContext;
use oxeye_core::endereye::EnderEyeThrow;
use oxeye_core::model::environment::{calculator_settings, standard_deviation_settings};
use oxeye_core::preferences::{Preferences, StrongholdModelType};
use oxeye_core::version::McVersion;

/// A tool's answer to one throw list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Answer {
    pub success: bool,
    pub chunk: (i32, i32),
    /// Certainty of the best prediction; 0 for a failed calculation.
    pub certainty: f64,
}

impl Answer {
    pub const FAILED: Answer = Answer { success: false, chunk: (0, 0), certainty: 0.0 };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Model {
    Classic,
    Robust,
}

impl Model {
    pub const ALL: [Model; 2] = [Model::Classic, Model::Robust];
}

pub fn calculator(version: McVersion, sigma: f64, model: Model) -> Calculator {
    let preferences = Preferences {
        sigma: sigma as f32,
        sigma_alt: sigma as f32,
        mc_version: version,
        stronghold_model: match model {
            Model::Classic => StrongholdModelType::Classic,
            Model::Robust => StrongholdModelType::Robust,
        },
        ..Preferences::default()
    };
    Calculator::new(calculator_settings(&preferences), standard_deviation_settings(&preferences))
}

/// Parses F3+C strings the way the app's clipboard path does.
pub fn parse_throws(clipboard: &[String]) -> Vec<EnderEyeThrow> {
    let crosshair_correction = Preferences::default().crosshair_correction;
    clipboard
        .iter()
        .map(|s| {
            let data = oxeye_input::parse_f3c(s).unwrap_or_else(|| panic!("unparsable F3+C: {s}"));
            EnderEyeThrow::normal(&data.player_position(), crosshair_correction)
        })
        .collect()
}

pub fn evaluate(calculator: &Calculator, throws: &[EnderEyeThrow], divine: &DivineContext) -> Answer {
    match calculator.triangulate(throws, divine) {
        Some(result) if result.success() => {
            let best = result.best_prediction().chunk;
            Answer { success: true, chunk: (best.x, best.z), certainty: best.weight }
        }
        _ => Answer::FAILED,
    }
}
