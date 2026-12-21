# oxeye-seedtest

An A/B harness that runs oxeye and the original Java Ninjabrain Bot on eye throws in **real Minecraft worlds** and
scores both against the true stronghold positions. Not published; not part of the app.

```sh
# oxeye only (both stronghold models), 2000 seeds per version
cargo run --release -p oxeye-seedtest -- --seeds 2000 --versions 1.16,1.21 --out target/seedtest/

# also the Java reference (needs git, mvn and a JDK on PATH; run from the repository root)
cargo run --release -p oxeye-seedtest -- --seeds 2000 --versions 1.16,1.21 --java --out target/seedtest/
```

It writes `report.md` (the tables) and `seedtest.csv` (one row per calculation and tool) to the output directory.
`--help` lists the options: σ values, start positions, scenario kinds, threads, `--no-all-valid`, `--keep-java`.
`cargo test -p oxeye-seedtest` runs a 20-seed smoke test without Java and the cubiomes cross-checks below.

## Ground truth: cubiomes

[cubiomes](https://github.com/Cubitect/cubiomes) (MIT, see `vendor/cubiomes/LICENSE`) is vendored at the commit in
`vendor/cubiomes/COMMIT` and built by `build.rs` with the `cc` crate. `csrc/shim.c` wraps `setupGenerator`,
`applySeed`, `initFirstStronghold`/`nextStronghold` (which runs Minecraft's biome check through `locateBiome`) and
`estimateSpawn`, so Rust never mirrors cubiomes' version-dependent `Generator` layout. Versions: `1.16` → `MC_1_16_1`,
`1.17`, `1.18` → `MC_1_18_2`, `1.19` → `MC_1_19_4`, `1.20` → `MC_1_20_6`, `1.21` → `MC_1_21_1`, `1.21.4` →
`MC_1_21_WD`.

**Conventions.** cubiomes reports each stronghold as its portal-room staircase block, `(chunk & ~15) + 4` on both
axes, so the start chunk is `pos >> 4`. It does not model eyes of ender. The eye's target is derived from that chunk
the way Minecraft does it: before 1.19, `ChunkGenerator.findNearestMapFeature` returns the chunk's (8, 8) block; from
1.19, `ConcentricRingsStructurePlacement` locates the chunk's (0, 0) block (strongholds have no `locate_offset`). This
is `McVersion::stronghold_chunk_coord` in oxeye and the same split in Ninjabrain Bot. The stronghold an eye flies to
is the one whose target is nearest the player's block, as in both code paths. Distance errors are measured to the
staircase, the block a player digs to.

**Cross-check** (`tests/cubiomes_reference.rs`):

- Seed 833464504239184780, Java 1.21.4+, published by mc-mod.net: spawn (40, −8), stronghold (276, −1484). cubiomes
  gives exactly this spawn from `estimateSpawn` and a stronghold staircase at exactly (276, −1484), for both
  `MC_1_21_1` and `MC_1_21_WD`.
- Seed 2823308131507773797, Java 1.15–1.16, published by craftmc.net as a stronghold exposed in a cave at (1145, 74,
  −876). cubiomes' `MC_1_16_1` staircase is at (1140, −860), 17 blocks from that wall, inside the stronghold.
- Every staircase is at (4, 4) within its chunk and within ±7 chunks of its ring position (the 112-block biome
  search), for 20 seeds of each version.

If no C compiler works at build time (`cc::Build::try_compile` fails) the crate still builds without the `cubiomes`
cfg: the tests skip and the CLI exits with an error, so the workspace build stays green. With MSVC, `-fwrapv` (which
cubiomes' makefile passes for wrapping signed arithmetic) has no equivalent and none is needed, as MSVC does not
optimise on signed overflow; `/std:c11` is passed for the anonymous unions in `Generator`.

## Scenarios

For each seed (64-bit, derived deterministically from `--seed-base` and the index), version, start, σ and kind:

- **Start**: `spawn` is up to 100 blocks from cubiomes' estimated spawn; `nether` is uniformly 0–3000 blocks from
  the origin, like a nether exit.
- **Throws**: the exact yaw towards the nearest stronghold's eye target (Minecraft's convention: 0 is +z, 90 is −x),
  plus Gaussian noise of σ ∈ {0.005, 0.01, 0.03, 0.1}°. Between throws the player walks 20–300 blocks sideways
  (perpendicular to the last eye) and up to 30 forward. Each throw becomes a real F3+C string, two decimals:
  `/execute in minecraft:overworld run tp @s x y z yaw pitch`.
- **Kinds**: `good` throws up to six good eyes (prefixes 1–6 are scored); `moved` makes one of the first two eyes
  0.1–2° off (log-uniform, measured while moving); `other-sh` sends one of the first two to the second-nearest
  stronghold. Bad-eye kinds are scored after 2 and 3 eyes.
- **Arms**: `real` uses cubiomes' strongholds. `all-valid` keeps each seed's ring positions but snaps them as if every
  biome were valid (uniform ±28 quarts, as in oxeye's simulation tests), which is what both priors assume. The
  player walks the same path in both; only the targets move. Java runs on the real arm only.

Both tools get identical clipboard text. oxeye parses it with `oxeye-input::parse_f3c` and runs `oxeye-core`'s
`Calculator` with default `Preferences` except σ (rounded to `f32` like the preference), version and the stronghold
model (classic and robust). Java goes through `tools/java-runner` (see its README): `git worktree add` of the
pinned `java-reference` commit under the output directory, `mvn compile`, the runner compiled against it, and the
requests batched over a few JVMs. The worktree is removed afterwards unless `--keep-java` is given.

## A real player's setup

`tests/player_setup.rs` pins one real setup: Minecraft 1.16.1, seed −3933725785919125789, and the stronghold the player
walked to at (1988, −492), which cubiomes reproduces exactly. The first run is the player's own two throws. The other
150 (`src/player.rs`) are simulated: the player
starts 300 to 1800 blocks away, steps 15 to 50 blocks sideways between eyes, aims within EyeZoom's 12 pixels, presses
F3+C and corrects with the angle hotkeys, at FOV 30 and with the calibrated σ of 0.003. oxeye gets them through the
app's own input path.

Ninjabrain Bot's answers to the same inputs are recorded in `tests/data/player_setup.json`, so the test needs no Java.
Regenerate them with `cargo run --release -p oxeye-seedtest -- --player-setup`. The classic model must give the same
chunk and certainty as Ninjabrain Bot; the robust model must find the stronghold in every run after two eyes.

## Metrics

Per tool, version, σ, eye count and kind: **hit** (best prediction is the chunk of the stronghold the first eye flies
to), **any** (it is some stronghold's chunk), mean certainty, ECE (10 bins) and Brier score of certainty against hit,
failure rate, and the distance from the predicted (4, 4) block to the real staircase. Also: eyes needed to reach 95%
certainty with good eyes (cap 6) and the hit rate at that point; classic oxeye vs Java agreement on every input; and
for biome snapping, how often strongholds stay at their ring position, their offsets, how often the true chunk is
one the prior thinks unlikely, and accuracy and calibration on real vs all-valid layouts.

## Limitations

- The human is synthetic: Gaussian angle error with a known σ that matches the tool's setting, perfect F3+C
  readings, simple movement. Real players have biased, heavy-tailed and correlated errors and misjudge their σ.
- No game runs. Eye flight, the nearest-stronghold choice and the target block follow the Minecraft source as
  described above, not observation; 1.18+ biome checks depend on cubiomes' noise reimplementation.
- Rings 1–2 only (nine strongholds per world), which always contain the nearest and second-nearest stronghold for
  the start positions used.
- Tier 2 (see `todo.md`) will throw real eyes on a real server to verify the eye mechanics end to end.
