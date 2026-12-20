//! Port of `datastate.calibrator.Calibrator`. Java types commands into Minecraft through a `KeyPresser`;
//! here the calibrator returns the keystrokes as [`CalibratorStep`]s for the caller to perform.

use crate::calculator::Calculator;
use crate::divine::DivineContext;
use crate::endereye::EnderEyeThrow;
use crate::math;
use crate::model::actions::endereye::change_last_angle;
use crate::model::domainmodel::ListComponent;
use crate::model::information::format_fixed;
use crate::position::{OverworldPosition, OverworldRay, PlayerPosition};
use crate::preferences::Preferences;
use crate::settings::{CalculatorSettings, StandardDeviationSettings};
use crate::stronghold::Chunk;
use crate::util::java_round;
use crate::version::McVersion;

/// Delay between key presses that Java sleeps for (`delay`), in milliseconds.
pub const KEY_PRESS_DELAY_MS: u64 = 150;

#[derive(Debug, Clone, PartialEq)]
pub enum CalibratorStep {
    /// Press enter (manual calibrators do this before reading the position).
    PressEnter,
    ReleaseC,
    /// Open the command prompt, paste the text and press enter.
    Command(String),
    Sleep {
        millis: u64,
    },
}

pub struct Calibrator {
    calculator: Calculator,
    throw_list: ListComponent<EnderEyeThrow>,
    ready_to_calibrate: bool,
    ready_to_read_clipboard: bool,
    stronghold: Option<Chunk>,
    last_x: f64,
    last_z: f64,
    divine_context: DivineContext,
    is_boat_throw_calibrator: bool,
    is_manual_calibrator: bool,
    random: Box<dyn FnMut() -> f64>,
}

impl Calibrator {
    /// `random` yields uniform values in [0, 1), like `Random.nextDouble`.
    pub fn new(
        calculator_settings: CalculatorSettings,
        is_boat_throw_calibrator: bool,
        is_manual_calibrator: bool,
        random: impl FnMut() -> f64 + 'static,
    ) -> Self {
        Self {
            calculator: Calculator::new(
                calculator_settings,
                StandardDeviationSettings { std: 0.2, alt_std: 0.2, manual_std: 0.2, boat_std: 0.2 },
            ),
            throw_list: ListComponent::new(100),
            ready_to_calibrate: false,
            ready_to_read_clipboard: true,
            stronghold: None,
            last_x: 0.0,
            last_z: 0.0,
            divine_context: DivineContext::new(None),
            is_boat_throw_calibrator,
            is_manual_calibrator,
            random: Box::new(random),
        }
    }

    /// `position` is a manual (pre 1.12) input; ignored by non-manual calibrators.
    pub fn on_new_limited_player_position_inputted(
        &mut self,
        position: &PlayerPosition,
        preferences: &Preferences,
    ) -> Vec<CalibratorStep> {
        if !self.is_manual_calibrator {
            return Vec::new();
        }
        let throw = if self.is_boat_throw_calibrator {
            EnderEyeThrow::boat(
                position,
                f64::from(preferences.sensitivity_manual),
                preferences.crosshair_correction,
                0.0,
            )
        } else {
            EnderEyeThrow::manual(position, preferences.crosshair_correction)
        };
        let correction_increments = (position.correction_increments != 0).then_some(position.correction_increments);
        self.add(throw, correction_increments, preferences)
    }

    /// `position` is an F3+C position; ignored by manual calibrators.
    pub fn on_new_detailed_player_position_inputted(
        &mut self,
        position: &PlayerPosition,
        preferences: &Preferences,
    ) -> Vec<CalibratorStep> {
        if self.is_manual_calibrator {
            return Vec::new();
        }
        let throw = if self.is_boat_throw_calibrator {
            EnderEyeThrow::boat(position, preferences.sensitivity_automatic, preferences.crosshair_correction, 0.0)
        } else {
            EnderEyeThrow::normal(position, preferences.crosshair_correction)
        };
        self.add(throw, None, preferences)
    }

    pub fn on_increment_hotkey(&mut self, preferences: &Preferences) {
        change_last_angle(&mut self.throw_list, preferences, 1);
    }

    pub fn on_decrement_hotkey(&mut self, preferences: &Preferences) {
        change_last_angle(&mut self.throw_list, preferences, -1);
    }

    fn add(
        &mut self,
        t: EnderEyeThrow,
        change_angle_increments: Option<i32>,
        preferences: &Preferences,
    ) -> Vec<CalibratorStep> {
        let mut steps = Vec::new();
        if !self.ready_to_read_clipboard {
            return steps;
        }
        if self.is_manual_calibrator {
            steps.push(CalibratorStep::PressEnter);
            steps.push(CalibratorStep::Sleep { millis: 60 });
        }
        steps.push(CalibratorStep::ReleaseC);
        if !self.ready_to_calibrate {
            self.do_command(&mut steps, "clear");
            steps.push(CalibratorStep::Sleep { millis: KEY_PRESS_DELAY_MS });
            self.do_command(&mut steps, "give @p minecraft:ender_eye");
            steps.push(CalibratorStep::Sleep { millis: KEY_PRESS_DELAY_MS });
            self.tp(&mut steps, 0.5, 0.5, 0.0, 0.0);
            self.ready_to_calibrate = true;
            return steps;
        }
        if self.distance_from_intended_position(&t) > 0.05 {
            // truncation error makes the distance non-zero
            self.do_command(&mut steps, "say Ignoring last throw because you moved.");
            let (last_x, last_z) = (self.last_x, self.last_z);
            self.tp(&mut steps, last_x, last_z, t.horizontal_angle(), -31.2);
            return steps;
        }
        self.throw_list.add(t);
        if let Some(increments) = change_angle_increments {
            change_last_angle(&mut self.throw_list, preferences, increments);
        }

        let prediction;
        let closest;
        match self.stronghold {
            None => {
                let result = self
                    .calculator
                    .triangulate(self.throw_list.get(), &self.divine_context)
                    .expect("the throw list is not empty");
                prediction = result.best_prediction().chunk;
                if 1.0 - prediction.weight < 1e-8 {
                    self.stronghold = Some(prediction);
                }
                closest = prediction;
            }
            Some(stronghold) => {
                closest = stronghold;
                prediction = stronghold;
            }
        }
        let delta_x = f64::from(closest.x * 16 + 8) - t.x_in_overworld();
        let delta_z = f64::from(closest.z * 16 + 8) - t.z_in_overworld();
        let phi = t.horizontal_angle() * std::f64::consts::PI / 180.0;
        let perpendicular_distance = 100.0;
        let mut next_x = t.x_in_overworld() + delta_x * 0.8 - math::cos(phi) * perpendicular_distance;
        let mut next_z = t.z_in_overworld() + delta_z * 0.8 - math::sin(phi) * perpendicular_distance;
        // Face in the general direction of the stronghold
        let mut next_alpha = alpha_towards(&prediction, next_x, next_z) + ((self.random)() - 0.5) * 10.0;
        if self.is_boat_throw_calibrator {
            let sensitivity = if self.is_manual_calibrator {
                f64::from(preferences.sensitivity_manual)
            } else {
                preferences.sensitivity_automatic
            };
            let pre_multiplier = sensitivity * f64::from(0.6f32) + f64::from(0.2f32);
            let pre_multiplier = pre_multiplier * pre_multiplier * pre_multiplier * 8.0;
            let min_inc = pre_multiplier * 0.15;
            next_alpha = f64::from((java_round(next_alpha / min_inc) as f64 * min_inc) as f32);
        }
        if self.is_manual_calibrator {
            next_x = next_x.floor() + 0.5;
            next_z = next_z.floor() + 0.5;
        }
        self.tp(&mut steps, next_x, next_z, next_alpha, -31.2);
        steps
    }

    fn distance_from_intended_position(&self, t: &EnderEyeThrow) -> f64 {
        let dx = self.last_x - t.x_in_overworld();
        let dz = self.last_z - t.z_in_overworld();
        (dx * dx + dz * dz).sqrt()
    }

    fn do_command(&self, steps: &mut Vec<CalibratorStep>, command: &str) {
        steps.push(CalibratorStep::Command(command.to_owned()));
    }

    fn tp(&mut self, steps: &mut Vec<CalibratorStep>, x: f64, z: f64, alpha: f64, theta: f64) {
        let fixed = |v: f64, d: usize| format_fixed(v, d);
        self.do_command(
            steps,
            &format!("tp @p {} 128 {} {} {}", fixed(x, 2), fixed(z, 2), fixed(alpha, 5), fixed(theta, 2)),
        );
        steps.push(CalibratorStep::Sleep { millis: KEY_PRESS_DELAY_MS });
        self.do_command(
            steps,
            &format!("setblock {} 250 {} minecraft:diamond_block", x.floor() as i32, z.floor() as i32),
        );
        steps.push(CalibratorStep::Sleep { millis: KEY_PRESS_DELAY_MS });
        self.do_command(
            steps,
            &format!("tp @p {} 251 {} {} {}", fixed(x, 2), fixed(z, 2), fixed(alpha, 5), fixed(theta, 2)),
        );
        self.last_x = x;
        self.last_z = z;
    }

    pub fn is_stronghold_determined(&self) -> bool {
        self.stronghold.is_some()
    }

    /// The estimated standard deviation, or -1 until the stronghold is determined.
    pub fn std(&self, version: McVersion) -> f64 {
        let Some(stronghold) = self.stronghold else { return -1.0 };
        let errors = stronghold.angle_errors(version, self.throw_list.get());
        // Assume 0 mean; unbiased up to the gamma function. Replace 0.5 with 1.5 if the mean is not assumed 0.
        let square_sum: f64 = errors.iter().map(|e| e * e).sum();
        (square_sum / (errors.len() as f64 - 0.5)).sqrt()
    }

    pub fn errors(&self, version: McVersion) -> Option<Vec<f64>> {
        self.stronghold.map(|s| s.angle_errors(version, self.throw_list.get()))
    }

    pub fn throws(&self) -> &[EnderEyeThrow] {
        self.throw_list.get()
    }

    pub fn is_ready_to_calibrate(&self) -> bool {
        self.ready_to_calibrate
    }

    pub fn num_throws(&self) -> usize {
        self.throw_list.len()
    }
}

fn alpha_towards(stronghold_chunk: &Chunk, x: f64, z: f64) -> f64 {
    let delta_x = f64::from(stronghold_chunk.x * 16 + 8) - x;
    let delta_z = f64::from(stronghold_chunk.z * 16 + 8) - z;
    -180.0 / std::f64::consts::PI * math::atan2(delta_x, delta_z)
}
