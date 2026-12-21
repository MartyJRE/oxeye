//! A real player's setup (see `player`): oxeye against the recorded answers of the original Ninjabrain Bot and the real
//! stronghold. Regenerate the data with `cargo run --release -p oxeye-seedtest -- --player-setup` (needs Java).

use oxeye_seedtest::cubiomes;
use oxeye_seedtest::oxeye::{Answer, Model};
use oxeye_seedtest::player::{self, Setup};

const CHUNK: (i32, i32) = (124, -31);

fn setup() -> Setup {
    serde_json::from_str(include_str!("data/player_setup.json")).unwrap()
}

fn hits(answers: impl Iterator<Item = Answer>) -> usize {
    answers.filter(|a| a.success && a.chunk == CHUNK).count()
}

#[test]
fn the_seed_has_the_stronghold_where_the_player_found_it() {
    if !cubiomes::available() {
        return;
    }
    let strongholds = cubiomes::strongholds(player::version(), player::SEED as u64, 9).unwrap();
    let found = strongholds.iter().find(|s| s.staircase == player::STRONGHOLD).expect("the stronghold exists");
    assert_eq!(found.chunk, CHUNK);
}

#[test]
fn classic_answers_like_ninjabrain_bot() {
    for (i, run) in setup().iter().enumerate() {
        let answers = player::ask_oxeye(run, Model::Classic);
        assert_eq!(answers.len(), run.java.len());
        for (eyes, (ours, java)) in answers.iter().zip(&run.java).enumerate() {
            let context = format!("run {i} after {} eyes: {ours:?} vs {java:?}", eyes + 1);
            match java {
                None => assert!(!ours.success, "{context}"),
                Some((x, z, certainty)) => {
                    assert!(ours.success && ours.chunk == (*x, *z), "{context}");
                    assert!((ours.certainty - certainty).abs() < 1e-9, "{context}");
                }
            }
        }
    }
}

/// Every run ends at the stronghold after two eyes, for Ninjabrain Bot too. One eye finds it in 93 of the 150 runs.
#[test]
fn two_eyes_always_find_the_stronghold() {
    let setup = setup();
    let robust: Vec<Vec<Answer>> = setup.iter().map(|r| player::ask_oxeye(r, Model::Robust)).collect();
    let after = |eyes: usize| hits(robust.iter().map(|a| a[eyes - 1]));
    assert!(after(1) >= 85, "{}", after(1));
    assert_eq!((after(2), after(3)), (setup.len(), setup.len()));
    let least_certain = robust.iter().map(|a| a[1].certainty).fold(1.0, f64::min);
    assert!(least_certain > 0.9, "{least_certain}");
}
