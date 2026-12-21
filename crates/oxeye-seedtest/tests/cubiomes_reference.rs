//! Cross-checks the vendored cubiomes against stronghold and spawn positions published for real seeds.

use oxeye_seedtest::cubiomes::{self, GameVersion};

fn version(label: &str) -> GameVersion {
    GameVersion::parse(label).unwrap()
}

#[test]
fn published_1_21_stronghold_and_spawn() {
    if !cubiomes::available() {
        eprintln!("cubiomes not built, skipping");
        return;
    }
    // mc-mod.net, seed 833464504239184780 (Java 1.21.4+): spawn 40, -8 and stronghold 276, -1484.
    for label in ["1.21", "1.21.4"] {
        let strongholds = cubiomes::strongholds(version(label), 833_464_504_239_184_780, 3).unwrap();
        assert!(strongholds.iter().any(|s| s.staircase == (276, -1484)), "{label}: {strongholds:?}");
        assert_eq!(cubiomes::estimate_spawn(version(label), 833_464_504_239_184_780), Some((40, -8)));
    }
}

#[test]
fn published_1_16_exposed_stronghold() {
    if !cubiomes::available() {
        return;
    }
    // craftmc.net, seed 2823308131507773797 (Java 1.15-1.16): stronghold exposed in a cave at 1145, 74, -876. The
    // staircase is one chunk away from that wall, well inside the stronghold's footprint.
    let strongholds = cubiomes::strongholds(version("1.16"), 2_823_308_131_507_773_797, 3).unwrap();
    let closest = strongholds
        .iter()
        .map(|s| f64::from(s.staircase.0 - 1145).hypot(f64::from(s.staircase.1 + 876)))
        .fold(f64::INFINITY, f64::min);
    assert!(closest < 48.0, "{strongholds:?}");
}

#[test]
fn staircase_is_four_four_and_biome_check_stays_within_snapping_radius() {
    if !cubiomes::available() {
        return;
    }
    for label in ["1.16", "1.21"] {
        for seed in 0..20u64 {
            let strongholds =
                cubiomes::strongholds(version(label), seed.wrapping_mul(0x9E37_79B9_7F4A_7C15), 9).unwrap();
            assert_eq!(strongholds.len(), 9);
            for s in strongholds {
                assert_eq!((s.staircase.0.rem_euclid(16), s.staircase.1.rem_euclid(16)), (4, 4));
                assert!((s.chunk.0 - s.ring_chunk.0).abs() <= 7 && (s.chunk.1 - s.ring_chunk.1).abs() <= 7, "{s:?}");
            }
        }
    }
}
