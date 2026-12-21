# TODO

- [x] **CI builds for Linux/macOS/Windows**: GitHub Actions matrix that runs `cargo clippy` and `cargo test` on every push, and on tags builds release binaries (macOS universal, Windows .exe, Linux x86_64) and attaches them to a GitHub release.
- [x] **Packaging and icon**: an original oxeye icon (SVG source → `.icns`/`.ico`/PNGs; not Ninjabrain's). `cargo-packager` produces a macOS `.app` + `.dmg`, a Windows installer (MSI or NSIS) and Linux `.deb` + AppImage with `.desktop` entries, attached to GitHub releases by CI. Switch the update checker's `asset_suffix` from `.jar` to the new assets. Decide on signing: unsigned means a Gatekeeper/SmartScreen warning on first run, and on macOS the Input Monitoring permission can reset on each update unless the build is consistently signed. Options are an Apple Developer ID ($99/yr) with notarization, and Windows Trusted Signing (~$10/mo).
- [x] **Slim the app**: eframe now uses `glow` (OpenGL) instead of `wgpu`, and the release profile has fat LTO, `codegen-units = 1`, `strip`, `opt-level = "s"` (`oxeye-core` stays at 3). `panic = "abort"` was rejected because the code recovers from poisoned locks after thread panics. Measured on macOS (cold builds, a busy machine, so build times are rough; CPU is noisy at +-0.15 s):

  | Step | Binary | Peak RSS | Startup CPU | Release build |
  |---|---|---|---|---|
  | Before (wgpu, default profile) | 23.2 MB | 107 MB | 1.29 s (0.28 s on an idle run)  | 7.6 min cold |
  | + fat LTO, cgu 1, strip | 14.2 MB | 107 MB | 0.80 s | 25.8 min cold |
  | + glow instead of wgpu | 10.4 MB | 106 MB | 0.26 s | 3.2 min (wgpu gone) |
  | + opt-level "s" | 8.5 MB | 107 MB | 0.38 s | 7.9 min |
  | + oxeye-core at opt-level 3 (chosen) | 8.6 MB | 107 MB | 0.54 s | not timed separately |

  RSS did not move: it is dominated by the framework and glyph atlas, not the renderer. Java original: 273 MB, 2.08 s. Glow keeps the transparent, undecorated window on macOS (checked). Windows and Linux still need CI/manual checks (transparency with OpenGL, `libegl1-mesa-dev` added to CI).
- [x] **Drop the Java code from the fork**, once the Rust port reaches parity. Delete `src/`, `pom.xml` and the Maven bits, and move `rust/` to the repo root. Keep the committed golden fixtures, since they no longer need Java to run. Keep `triangulation.pdf` and `docs/` if they still apply.
- [ ] **In-game overlay (after parity)**: a transparent, click-through, always-on-top egui window that follows the Minecraft window (use the active-instance detection for its position) and looks like part of the HUD, with an OFL pixel font such as Monocraft, not Mojang's font. It shows the prediction, certainty and distance from the last F3+C, plus the next-throw hint as an arrow and "~N blocks" relative to the facing of the last throw (`NextThrowDirectionInformationProvider`). It can optionally show only while F3 is open, via the passive key listener. Values refresh on each F3+C; there is no live tracking. Needs borderless/windowed on Windows, the fullscreen-auxiliary window behaviour on macOS, and won't work on Wayland. Check the current MCSR/speedrun.com rules on drawing over the game window first. Martin plays windowed/borderless, which suits this approach. Keep the Rust HTTP API v1 byte-compatible anyway, because tools like Toolscreen render their own Ninjabrain panels from it.
- [x] **Auto-detect game height and FOV for pixel adjustment**: when F3+C comes in, read the active Minecraft window's client height via the platform crate. On Windows that's `GetClientRect`, DPI-aware. On macOS it's window bounds × the backing scale factor, which may need Screen Recording permission. On Linux it's X11 only, not Wayland. Read `fov` from the instance's `options.txt` (the bot already knows the instance dir from saves reading; check the encoding per MC version). Use both in the tall-resolution step in `ChangeLastAngleAction` instead of the hard-coded `resolutionHeight` and the 30° vertical FOV assumed by `tan(15°)`. Show the detected values in settings, keep the manual values as fallback/override, and record the detected height on each throw so later corrections use the height from measuring time.
- [x] **Investigate blind highroll chunk offset**: a real bug. Chunks were placed at `16c - 8` instead of `16c + 8` (pre-1.19) or `16c` (1.19+). Fixed in Java and Rust, and verified against a 50-million-world simulation.
- [x] **Rename crates to oxeye**: `nbb-*` → `oxeye-*`, binary named `oxeye`.
- [x] **Attribution to Ninjabrain1**: the README has an oxeye section (unofficial fork, credits, status, the fixes made, a GPL-3.0 modification notice dated 2026-12-20, and a caveat that oxeye isn't itself a listed speedrun resource). The About window credits Ninjabrain1, and the workspace `Cargo.toml` has `license = "GPL-3.0-only"` and `repository`.

- [ ] **Final README pass at parity**: once the remaining items land, update the Status table to done, swap "Building from source" for the release download as the primary path, drop the remaining mentions of the Java app (the `java-reference` history note, the settings-import line and the "Fixes made" section), replace the demo GIF with an oxeye recording, and re-check every link.

- [ ] **Deep audit with a Fable agent (after everything else is done)**: requested by Martin. Run one Fable-model agent on a thorough sweep of the whole codebase for bugs, robustness issues and improvements, each finding verified with a test or a reproduction, not just a report. Include a research track for a more accurate model, implemented as an opt-in "v2" model beside the Java-faithful one, so golden parity stays intact. Each candidate must prove it is better on the calibration simulation (Brier/ECE, hit rate) across σ settings, 1 to 3 eyes, boat and divine. Ideas to evaluate:
  - A heavy-tailed or mixture error model (Gaussian plus an outlier component) that tolerates one mismeasured eye.
  - Modelling pixel quantization exactly (uniform convolved with Gaussian) instead of as extra variance.
  - Learning σ online from the player's own throw history (hierarchical/Bayesian), instead of a fixed setting.
  - Removing approximations: the K=7 closest-stronghold integral, the low-weight average, and the radial-only snapping.
  - Log-space weights.
  - Offset throws (beesnation's fork, based on Java 1.3.2, idea only): measuring the eye after moving from the throw position. Intersect the measured ray with the eye's ~12-block travel circle to recover the true throw angle. Its constants are unvalidated; check them against real data.
  - Cross-check test vectors against Timer-u/ninjabrain-fabricated, the only independent re-port of the math (GPL-3.0).
  - UI ideas from joshmarketingnl/ninjabrain-dark: a compact mode and an angle colour gradient.
  - Staircase block: check in Minecraft's stronghold code (StartPiece/StairsDown orientBox offsets per facing) which block is inside the starting staircase for every facing. Display that instead of a fixed (4,4), or show "±1 block", since users see the shown block as one off for some facings.
  - A σ per throw, chosen automatically from the detected measuring method (boat state, a tall window at F3+C time meaning zoomed, FOV from options.txt), so quick unzoomed throws and careful zoomed throws are weighted correctly in the same session.

- [x] **Upstream pickups** (from a scan of Ninjabrain1/Ninjabrain-Bot on 2026-12-21), batch done 2026-12-21 except the leftovers listed below.
  - [x] #213 configurable API port with a clear bind error in Settings; changing it restarts the server.
  - [x] #71, #194 End detection: a pre-generated End (at most 4 region files, all written within 2 minutes of the world folder's creation) no longer counts as entered. Prism: the console `java.exe` and instance names containing ` - ` are now recognised. The exact cause of #194 is not known from the issue (only logs are linked), so this is a best guess; needs a check on Windows with Prism.
  - [x] #62, #70 "too far from the strongholds" message for both models (classic and robust).
  - [x] #195, #115 restored boat state is validated; the default boat type now follows the setting at runtime.
  - [x] #198 regression test.
  - [x] #207 keep-only-most-recent-throw hotkey. #122, #206 +N/-N and half-step hotkeys (also covers CellyOrDead's nudge by 4). #210 custom world names. #200 auto reset minutes.
  - [x] Recovery: calibration history with Restore, reset section, reset all.
  - [x] From forks: HTTP action API (also upstream PR #179's `input-keys` and `input-clipboard`), overlay hide-when-idle toggle, `26.x` test, Wayland clipboard through `wl-paste --watch`.
  - [ ] Skipped for now: auto-lock once the prediction is certain (FishDuper's idea; changes what a throw does, needs its own design) and a force-update hotkey (Jackzombie; the alternative clipboard reader already has the force-read path, unclear what is wanted).
  - [ ] Later: upstream's `calc-state` route of PR #179 once it is merged. Mouse buttons and chord hotkeys (#189, #173). A uniform 1.9-1.12 angle error model (#130), on the robust-model track. Calibration typing on Wayland: copy the command instead of typing it (#180, #113).
  - [ ] Translations: the `settings.auto_reset` text still says "15 minutes" in the non-English bundles, and the new settings strings are English only.

## Later ideas (not planned)

- **Practice-only Fabric mod**: draw the prediction into the real F3 screen/HUD, with a live distance and a compass arrow from the player's actual position and facing, no F3+C needed. Not legal for verified runs, so it's practice/casual only and a separate project. Revisit after the overlay ships.
