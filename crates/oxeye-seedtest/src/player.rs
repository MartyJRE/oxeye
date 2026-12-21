//! One real player's setup, as a regression test: Minecraft 1.16.1, a seed where they walked to the stronghold, throws
//! measured in Toolscreen's EyeZoom with pixel corrections, and the σ they calibrated. The first run is the player's
//! own, the others are simulated.

use std::f64::consts::PI;

use oxeye_core::endereye::DetectedGameView;
use oxeye_core::model::actions::endereye::{tall_step_degrees, ChangeLastAngleAction};
use oxeye_core::model::input::PlayerPositionInputHandler;
use oxeye_core::model::ModelState;
use oxeye_core::preferences::{AngleAdjustmentType, Preferences, StrongholdModelType};
use serde::{Deserialize, Serialize};

use crate::cubiomes::{self, GameVersion};
use crate::java::{version_name, JavaRunner, Request};
use crate::oxeye::{Answer, Model};
use crate::rng::Rng;
use crate::scenario::{f3c, yaw_to};

pub const SEED: i64 = -3933725785919125789;
/// Where the player found the portal staircase.
pub const STRONGHOLD: (i32, i32) = (1988, -492);
/// Calibrated in oxeye: 0.0026, which F3+C's two decimals make closer to 0.003.
pub const SIGMA: f64 = 0.003;
/// EyeZoom renders the game 16384 px tall inside a window of 1300 px.
pub const ZOOM_HEIGHT: f64 = 16384.0;
pub const WINDOW_HEIGHT: f64 = 1300.0;
/// FOV 30 is what Ninjabrain Bot's step assumes.
pub const FOV: f64 = 30.0;
/// EyeZoom shows this many pixels to each side.
const ZOOM_PIXELS: f64 = 12.0;
/// Misjudging the middle of the eye, in pixels.
const PIXEL_ERROR: f64 = 0.35;
const RUNS: usize = 150;
const EYES: usize = 3;

pub fn version() -> GameVersion {
    GameVersion::parse("1.16.1").expect("known version")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    /// F3+C texts, one per eye.
    pub throws: Vec<String>,
    /// Presses of the angle hotkeys after each throw.
    pub corrections: Vec<i32>,
    /// Ninjabrain Bot's best chunk and certainty after 1, 2, ... eyes; `None` when it failed.
    pub java: Vec<Option<(i32, i32, f64)>>,
}

pub type Setup = Vec<Run>;

/// The two eyes the player really threw. The height and pitch were not noted, so they are typical values.
pub fn recorded() -> Run {
    Run {
        throws: vec![f3c(1003.13, 70.0, -2007.42, -33.05, -31.6), f3c(1069.59, 70.0, -2035.33, -30.79, -31.6)],
        corrections: vec![-1, -5],
        java: Vec::new(),
    }
}

/// The recorded run, then runs where the player leaves the nether 300 to 1800 blocks from the stronghold and steps 15 to 50 blocks sideways
/// between eyes. `None` without cubiomes.
pub fn generate() -> Option<Setup> {
    let game = version();
    let strongholds = cubiomes::strongholds(game, SEED as u64, 9)?;
    let targets: Vec<(f64, f64)> = strongholds.iter().map(|s| s.eye_target(game.mc())).collect();
    let goal = strongholds.iter().position(|s| s.staircase == STRONGHOLD).expect("the stronghold exists");
    let nearest = |x: f64, z: f64| {
        let distance = |t: &(f64, f64)| (t.0 - x.floor()).hypot(t.1 - z.floor());
        (0..targets.len()).min_by(|&a, &b| distance(&targets[a]).total_cmp(&distance(&targets[b])))
    };
    let mut rng = Rng::keyed(&[SEED as u64, 0xE7E]);
    let mut runs = vec![recorded()];
    while runs.len() <= RUNS {
        let (r, phi) = (rng.range(300.0, 1800.0), rng.range(0.0, 2.0 * PI));
        let (mut x, mut z) = (targets[goal].0 + r * phi.cos(), targets[goal].1 + r * phi.sin());
        let mut run = Run { throws: Vec::new(), corrections: Vec::new(), java: Vec::new() };
        let mut reachable = true;
        for eye in 0..EYES {
            let (tx, tz) = targets[goal];
            if eye > 0 {
                let bearing = (tz - z).atan2(tx - x);
                let sideways = rng.range(15.0, 50.0) * rng.sign();
                x -= bearing.sin() * sideways;
                z += bearing.cos() * sideways;
            }
            // F3+C has two decimals, and the player stands where it says.
            (x, z) = ((x * 100.0).round() / 100.0, (z * 100.0).round() / 100.0);
            reachable &= nearest(x, z) == Some(goal);
            let yaw = yaw_to(x, z, tx, tz);
            // The eye is drawn slightly off its flight line, because the server rounds its movement.
            let seen = yaw + 0.000824 * (yaw + 45.0).to_radians().sin();
            let pitch = -31.6 + rng.gaussian() * 0.2;
            let step = tall_step_degrees(FOV, ZOOM_HEIGHT, pitch);
            let aimed = seen + rng.range(-ZOOM_PIXELS, ZOOM_PIXELS) * step;
            run.throws.push(f3c(x, 70.0, z, aimed, pitch));
            run.corrections.push(((seen - aimed) / step + rng.gaussian() * PIXEL_ERROR).round() as i32);
        }
        if reachable {
            runs.push(run);
        }
    }
    Some(runs)
}

pub fn ask_java(setup: &mut Setup, runner: &JavaRunner) -> Result<(), String> {
    let mut requests = Vec::new();
    for run in setup.iter() {
        for eyes in 1..=run.throws.len() {
            requests.push(Request {
                id: requests.len(),
                version: version_name(version().mc()),
                sigma: SIGMA,
                throws: &run.throws[..eyes],
                corrections: &run.corrections[..eyes],
            });
        }
    }
    let mut answers = runner.answer(&requests, 2)?.into_iter();
    drop(requests);
    for run in setup {
        run.java = answers
            .by_ref()
            .take(run.throws.len())
            .map(|a| a.success.then_some((a.chunk.0, a.chunk.1, a.certainty)))
            .collect();
    }
    Ok(())
}

/// One run per line, so that a regenerated file has a readable diff.
pub fn to_json(setup: &Setup) -> String {
    let runs: Vec<String> = setup.iter().map(|r| serde_json::to_string(r).expect("serializable")).collect();
    format!("[\n{}\n]\n", runs.join(",\n"))
}

/// oxeye's answers after 1, 2, ... eyes, through the same path as in the app: F3+C, detected window, angle hotkeys.
pub fn ask_oxeye(run: &Run, model: Model) -> Vec<Answer> {
    let mut state = ModelState::new(Preferences {
        mc_version: version().mc(),
        angle_adjustment_type: AngleAdjustmentType::Tall,
        resolution_height: ZOOM_HEIGHT as f32,
        sigma_zoomed: SIGMA as f32,
        stronghold_model: match model {
            Model::Classic => StrongholdModelType::Classic,
            Model::Robust => StrongholdModelType::Robust,
        },
        ..Preferences::default()
    });
    state.set_detected_game_view(DetectedGameView { height: Some(WINDOW_HEIGHT), fov: Some(FOV) });
    let mut answers = Vec::new();
    for (text, &correction) in run.throws.iter().zip(&run.corrections) {
        let data = oxeye_input::parse_f3c(text).expect("an F3+C text");
        PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut state, data.player_position());
        for _ in 0..correction.abs() {
            state.execute_immediately(&[&ChangeLastAngleAction::new(correction.signum())]);
        }
        assert!(state.throws().last().is_some_and(|t| t.zoomed), "an EyeZoom throw uses the zoomed sigma");
        answers.push(match state.calculator_result().filter(|r| r.success()).map(|r| r.best_prediction().chunk) {
            Some(best) => Answer { success: true, chunk: (best.x, best.z), certainty: best.weight },
            None => Answer::FAILED,
        });
    }
    answers
}
