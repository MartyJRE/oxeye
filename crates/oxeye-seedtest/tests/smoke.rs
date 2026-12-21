//! A small end-to-end run without Java: real worlds from cubiomes, both oxeye models, report and CSV.

use oxeye_seedtest::cubiomes::{self, GameVersion};
use oxeye_seedtest::harness::{self, Config, Tool};
use oxeye_seedtest::report;
use oxeye_seedtest::scenario::{Kind, Start};

#[test]
fn twenty_seeds_end_to_end() {
    if !cubiomes::available() {
        eprintln!("cubiomes not built, skipping");
        return;
    }
    let config = Config {
        seeds: 20,
        versions: vec![GameVersion::parse("1.16").unwrap(), GameVersion::parse("1.21").unwrap()],
        sigmas: vec![0.01],
        starts: vec![Start::NetherExit],
        kinds: vec![Kind::Good, Kind::OtherStronghold],
        ..Config::default()
    };
    let results = harness::run(config).unwrap();
    assert_eq!(results.worlds.len(), 40);
    assert!(!results.java_ran);
    // With sigma 0.01 two good eyes almost always find the stronghold the first eye pointed at.
    for tool in [Tool::Classic, Tool::Robust] {
        let hit = report::hit_rate(&results, tool, 2);
        assert!(hit > 0.7, "{tool:?}: {hit}");
    }
    let md = report::markdown(&results, "smoke");
    assert!(md.contains("## Good eyes, real seeds") && md.contains("## Biome snapping"));
    let csv = std::env::temp_dir().join(format!("oxeye-seedtest-smoke-{}.csv", std::process::id()));
    report::write_csv(&results, &csv).unwrap();
    let rows = std::fs::read_to_string(&csv).unwrap().lines().count();
    std::fs::remove_file(&csv).unwrap();
    // Header, then two tools per evaluation.
    assert_eq!(rows, 1 + 2 * results.evaluations.len());
}

#[test]
fn deterministic() {
    if !cubiomes::available() {
        return;
    }
    let config = Config {
        seeds: 3,
        versions: vec![GameVersion::parse("1.16").unwrap()],
        sigmas: vec![0.03],
        ..Config::default()
    };
    let a = harness::run(config.clone()).unwrap();
    let b = harness::run(Config { threads: 1, ..config }).unwrap();
    let throws = |r: &harness::Results| r.scenarios.iter().flat_map(|s| s.throws.clone()).collect::<Vec<_>>();
    assert_eq!(throws(&a), throws(&b));
    let answers =
        |r: &harness::Results| r.evaluations.iter().map(|e| (e.classic.chunk, e.robust.chunk)).collect::<Vec<_>>();
    assert_eq!(answers(&a), answers(&b));
}
