<p align="center"><img src="crates/oxeye-app/assets/icon/png/oxeye-256.png" width="128" alt="oxeye icon"></p>

# oxeye

**oxeye is a native Rust port of [Ninjabrain Bot](https://github.com/Ninjabrain1/Ninjabrain-Bot)**, the stronghold calculator for Minecraft speedrunning by Ninjabrain1. It's a fork that aims for full feature parity with the original, as a single native app for Windows, macOS and Linux, with no Java required.

oxeye is an unofficial fork. It is not affiliated with or endorsed by Ninjabrain1. The calculator's design, the Bayesian stronghold model ([Predicting stronghold locations with Bayesian statistics](triangulation.pdf)) and the features all come from the original project and its contributors. Please send support questions about Ninjabrain Bot itself upstream.

**Prefer the original app?** [`java/`](java) has Ninjabrain Bot 1.5.2 itself, still in Java, with the bugs found during the port fixed and oxeye's robust model, guided calibration, zoomed throws and extra hotkeys added.

## Installing

Download the file for your system from the [releases page](https://github.com/MartyJRE/oxeye/releases):

| System | File |
|---|---|
| macOS (Apple silicon and Intel) | `oxeye-<version>-macos-universal.dmg` |
| Windows | `oxeye-<version>-windows-x64-setup.exe` (installer) or `oxeye-<version>-windows-x64.zip` (portable) |
| Linux | `oxeye-<version>-linux-amd64.deb` or `oxeye-<version>-linux-x86_64.AppImage` |

The builds are not code signed yet, so your OS warns you once on first start:

- **macOS:** open oxeye, then allow it under System Settings > Privacy & Security > **Open Anyway**. If macOS says the app is damaged, run `xattr -dr com.apple.quarantine /Applications/oxeye.app`. For global hotkeys, grant Input Monitoring in the same place; you may need to grant it again after an update.
- **Windows:** when SmartScreen says "Windows protected your PC", click **More info**, then **Run anyway**.
- **Linux:** install the `.deb` with `sudo apt install ./oxeye-*.deb`, or make the AppImage executable (`chmod +x`) and run it. X11 only for now: global hotkeys and window detection aren't available under Wayland, but the clipboard works there with `wl-clipboard` installed and the API actions can stand in for hotkeys (see below).

On first start, oxeye imports your existing Ninjabrain Bot settings once. It only reads them and never changes the original app's settings.

## Status

**Alpha.** The first release is [v0.1.0-alpha.1](https://github.com/MartyJRE/oxeye/releases); expect rough edges. The Rust code was checked against thousands of scenarios recorded from the original Java implementation (kept on the [`java-reference`](https://github.com/MartyJRE/oxeye/tree/java-reference) branch) and matches them to within 1e-9.

| Part | State |
|---|---|
| Stronghold math and models (classic and robust, robust is the default) | Done |
| Throws, undo/redo, hotkeys, boat, all advancements, calibrator | Done |
| Clipboard input, global hotkeys, Minecraft instance detection | Done |
| HTTP API v1 (byte-compatible with upstream) and the local-only action API | Done |
| Translations, themes, OBS overlay, update checker | Done |
| Main window, settings, guided calibration, theme editor | Done |
| Installers for Windows, macOS and Linux | Done |
| In-game overlay | Planned |
| Smaller build | Planned |

## What's different from Ninjabrain Bot

- **Robust model (default):** the classic model, which matches Ninjabrain Bot, is still available in the settings. The robust model also allows for a mismeasured eye, so one bad throw doesn't sink the result. In simulations with one bad eye at a standard deviation of 0.005, the right stronghold was hit 97% of the time instead of 13%; with an eye thrown at a different stronghold, 99% instead of 3%.
- **Guided calibration:** the standard deviation calibration checks your settings against the game, rejects bad throws with the reason, flags outliers, offers to fix a crosshair offset and shows how the certainty changes before saving (see the FAQ).
- **Game height and FOV detection:** the window height (Windows, macOS, X11) and the FOV from `options.txt` are read when F3+C comes in and used for the tall-resolution pixel steps. Toolscreen's EyeZoom keeps the window at its normal size, so the height can't be read there: the resolution height setting is used instead and has to match EyeZoom's (16384 by default).
- **More hotkeys:** keep only the most recent throw, ignore the last throw, `+N` and `-N` steps to the last angle (N is configurable) and half steps. The auto reset time is configurable too.
- **Verified-run mode:** one switch that limits oxeye to what Ninjabrain Bot 1.5.2 does, for runs you submit, and shows a badge with the version and build under the window and the OBS overlay (see the FAQ).
- **Zoomed standard deviation:** a zoomed throw (the angle adjustment type is "Tall resolution", or the game window was a tall resolution at F3+C) uses its own standard deviation (default 0.007, set by the guided calibration's zoomed method) and is marked `Z` in the throw list. In simulated sessions mixing quick and zoomed throws this raised the hit rate from 69% to 91% with two eyes. On by default.
- **Configurable API port:** the HTTP API listens on 52533 by default. If that port is taken, or reserved by Windows (Hyper-V can reserve it), the advanced settings show an error and you can pick another (1024 to 65535). Changing it restarts the server. Like Ninjabrain Bot, it listens on every network interface so a second streaming PC can read it; "API: listen on this computer only" restricts it to `127.0.0.1`.
- **Action API:** with "Allow control through the API" switched on (off by default), these endpoints run the same actions as the hotkeys. They only accept `POST`; any other method gets `405 Method Not Allowed` with `Allow: POST`, because a web page can make your browser send a `GET`:

  ```
  /api/v1/action/reset | undo | redo | increment | decrement | toggle-alt-std
                       | toggle-boat | toggle-mod360 | toggle-lock | ignore-last | keep-last
  ```

  They answer `success`. Upstream's Input API draft (PR #179) is supported as well: `POST /api/v1/input-keys` with a JSON list such as `[["hotkey_increment", 3], "hotkey_reset"]` (at most 50 repeats each, the names are the hotkey preference names), and `POST /api/v1/input-clipboard` with the text of an F3+C as the body, which is useful on Wayland or for tools that type it. Control requests are only served to programs on the same computer, never to the network, and they are refused when they carry an `Origin` or cross-site `Sec-Fetch-Site` header or a `Host` that is not `localhost`, so a web page can't press your hotkeys. Reading the state works as before and doesn't need the setting. Verified-run mode switches the action API off; reading stays available.

  To bind an action to a key in waywall, Toolscreen or a script, send a POST, for example `curl -X POST http://localhost:52533/api/v1/action/undo`. A plain `curl http://localhost:52533/api/v1/action/undo` (a GET) no longer works.
- **Wayland clipboard:** on a Wayland session with `wl-paste` installed (package `wl-clipboard`), oxeye follows the clipboard through `wl-paste --watch`, so F3+C is picked up without oxeye being focused. Without it, oxeye polls the clipboard.
- **Smaller extras:** custom world names in F3+C (`<name>_nether`, `<name>_the_end`, and any `minecraft:` world as the Overworld), a clearer message when the first eye was thrown too far from any stronghold, a calibration history with a Restore button, per-tab and full settings resets (the full reset keeps hotkeys, language, themes and window position unless you tick the box), and an option to draw the overlay while idle.
- **Native size:** currently a 21.7 MB binary using about 105 MB of memory (peak RSS, measured on macOS), against 273 MB for the Java version. A slimming pass is in progress.

### Fixes

Porting meant checking every calculation against the original, which turned up a few bugs. They're fixed in oxeye:

- **Blind mode:** the biome-snapping step read its probability grid mirrored across the diagonal, so blind highroll probabilities came from the wrong chunks. The fixed values match a 20-million-world simulation of Minecraft's stronghold generation.
- **Blind highroll distance:** the chance of a stronghold within 400 blocks was measured from a point 16 blocks off per axis (8 from 1.19), and ignored the game version. It was off by up to 40%, and the corrected values match a 50-million-world simulation.
- **Advanced statistics:** chunks just outside a stronghold ring could keep probability, and in rare cases a chunk where no stronghold can generate was shown at up to 99.99% certainty.
- **NaN results:** a player standing exactly on a diagonal (x = ±z), or throws that contradict every chunk, could make the certainty NaN.
- Smaller fixes: rounding that produced tiny negative probabilities, a missing bounds check that could exhaust memory for throws far outside the rings, a crash in the fossil-divine angle lookup, and clipboard input with NaN or Infinity coordinates being accepted.

The certainty the calculator shows was also checked against a simulation of Minecraft's real stronghold generation, and it is **calibrated**: a 70% prediction is right about 70% of the time, as long as your standard deviation setting matches how precisely you actually measure. If your certainty seems low, run the standard deviation calibration (see the FAQ below).

The full audit report is in [`docs/audit-2026-12.md`](docs/audit-2026-12.md).

## Reporting a problem

When something stops working, press **Settings > Advanced > Copy debug report** right away, before restarting, and paste it into an [issue](https://github.com/MartyJRE/oxeye/issues). It has the version, settings, what still responds and the latest log lines, with your home folder left out. **Debug mode** adds more detail, including your F3+C coordinates. The [Java version](java) has the same.

## Code signing policy

Builds are not signed yet. Once oxeye has a stable release, the plan is to apply for free signing of the Windows builds through [SignPath Foundation](https://signpath.org).

- Committer, reviewer and approver: [MartyJRE](https://github.com/MartyJRE)
- Release files are built from this repository by [GitHub Actions](.github/workflows/release.yml), never on a personal machine.

### Privacy

oxeye has no telemetry, accounts or ads. Your throws, coordinates and settings stay on your computer, apart from these two features:

- **Update check** (on by default): on startup, oxeye asks GitHub's API for the list of releases. GitHub sees your IP address, as with any web request ([GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement)). You can turn it off in the settings.
- **HTTP API** (off by default): when you turn it on, programs that can reach your computer over the network can read the calculator's data. A setting limits it to your own computer.

## Building from source

oxeye needs a current stable Rust (1.95 or newer). From the repository root:

```sh
cargo run -p oxeye-app
```

On macOS, global hotkeys need the Input Monitoring permission; when you start oxeye from a terminal, macOS uses the terminal's permission.

## Credits and license

- **Original project:** [Ninjabrain Bot](https://github.com/Ninjabrain1/Ninjabrain-Bot) by Ninjabrain1 and contributors.
- **Font:** Open Sans (Apache License 2.0).
- **License:** oxeye is licensed under the [GNU General Public License v3.0](LICENSE), like the original.
- **Modification notice:** this is a modified version of Ninjabrain Bot. Starting on 20 December 2026, it was rewritten in Rust, renamed oxeye, given a new icon, and had the bug fixes listed above applied. The original code, with those fixes, is kept on the branch linked under Status, and in [`java/`](java) without the test tooling.

---

# About the calculator

The rest of this README is adapted from the original Ninjabrain Bot README. Everything in it applies to oxeye too: oxeye has the same features, settings and behaviour.

![The original Ninjabrain Bot calculating a stronghold from two eye throws](docs/assets/demo.gif)

*The original Ninjabrain Bot window. oxeye's window looks different, but the workflow is the same.*

## Video guides

- [Beginner guide (2026)](https://www.youtube.com/watch?v=XmikooWmIAM) by K4yfour
- [Longer guide](https://www.youtube.com/watch?v=Rx8i7e5lu7g) by Four

## Features

### Core calculator

- Stronghold prediction from any number of eye throws
- Estimated probability for each candidate stronghold location
- Models player measurement error and stronghold-generation mechanics
- Built-in standard deviation calibration
- Subpixel angle adjustment
- Direction and distance updates while travelling

### Additional features

- Blind-coordinate evaluation from the Nether
- Fossil divine calculations, including combined divine and eye measurements
- High-precision [boat measurements](https://github.com/Ninjabrain1/Ninjabrain-Bot/wiki/Boat-measurements)
- [All Advancements mode](https://github.com/Ninjabrain1/Ninjabrain-Bot/wiki/All-advancements-mode-with-Minecraft-version-1.20-and-later)
- OBS overlay that automatically hides when no result is displayed
- [HTTP API](https://github.com/Ninjabrain1/Ninjabrain-Bot/wiki/API) for integrations
- Configurable themes, hotkeys, and community translations

## How it works

Traditional triangulation intersects the lines created by two eye throws and effectively assumes that both angles were measured perfectly. In practice, manually aiming at an eye introduces error, especially over long distances.

Ninjabrain Bot treats each measured angle as a noisy observation. It uses a calibrated normal distribution to model the player's measurement error, then applies Bayes' theorem to update the probability of candidate stronghold chunks after every throw. The prior model accounts for stronghold rings, chunk and biome snapping, and the fact that an eye points towards the nearest stronghold.

The displayed certainty is an estimated probability produced by this model. Its reliability depends on the model's assumptions and on using a standard deviation that reflects the player's actual measurement accuracy.

## FAQ

<details>
<summary><strong>Is this legal to use in speedruns?</strong></summary>

Stronghold calculators were unbanned for Minecraft speedruns on December 9, 2021. The current [rules](https://github.com/Minecraft-Java-Edition-Speedrunning/rules) (v9) whitelist Ninjabrain Bot up to v1.5.2 by name (A.11.7.a) and forbid other external tools (A.11.8).

**oxeye is not on that list, so don't use it in verified runs yet.** Unlisted tools can be approved by the moderators through a speedrun.com forum thread (A.11.9), which requires public source code and that the tool only uses position, angle, dimension and block data from the F3 menu. oxeye hasn't been approved; the request is pending. Until then, use it for practice, or use the original Ninjabrain Bot for runs you submit. MCSR Ranked has its own rules; check those separately.

**Verified-run mode** (Settings > Basic) is what an approval would cover. It makes oxeye calculate as Ninjabrain Bot 1.5.2 does and use only F3+C data:

- the classic model, whatever the model setting says (the setting itself is kept);
- no game window size or `options.txt` reading at all, and the tall-resolution step uses your manual height with 1.5.2's fixed 30° FOV;
- the hotkeys and actions 1.5.2 doesn't have (keep last throw, +N/-N, half steps, ignore last throw) and the ignore/trust overrides on throws do nothing;
- no zoomed standard deviation, so each throw type uses one standard deviation as in 1.5.2;
- custom world names in F3+C are read as 1.5.2 reads them;
- one difference stays: F3+C at the same spot is read again after a reset, where 1.5.2 ignores the identical text (Windows and macOS);
- the action API is off; the read-only API v1 stays on.

The mode can only be switched while no throws are recorded. While it is on, a yellow badge reading "Verified-run mode", the oxeye version and the build's commit is drawn under the main window and the OBS overlay image, whatever the theme, translucency or overlay hiding settings. When it is off, a small "Practice" label is shown in the same place, so a missing badge stands out on a recording. A test replays every Java golden fixture through oxeye with the mode on and requires Java's results.

The badge is tamper-evident, not tamper-proof: oxeye is open source, so anyone could build a copy that shows the badge and does something else. That is the same trust model as Ninjabrain Bot itself, which can also be modified. The build commit lets a verifier check which source a release was built from.

Check the current category rules before submitting a run.

- [Calculators Unbanned announcement](https://www.speedrun.com/mc/news/j430mgx5)
- [Ninjabrain Bot speedrun.com resource](https://www.speedrun.com/mc/resources/8xmdp)

</details>

<details>
<summary><strong>The calculator said it was 100% certain but still missed the stronghold. What went wrong?</strong></summary>

You most likely moved while throwing one of the eyes. It takes longer than many players expect to come to a complete stop. Your coordinates may appear stationary in the F3 screen while client-server desynchronization still affects the throw.

Wait before throwing, or push yourself into a corner between two blocks to stop quickly. This also appears to prevent the same desynchronization issue.

The certainty value is an estimate based on the measurements and configured standard deviation. Incorrect measurements or an unrealistically low standard deviation can make the result overconfident.

</details>

<details>
<summary><strong>Can I use subpixel adjustment, like in perfect travel?</strong></summary>

Yes. In the advanced settings, assign hotkeys for `+0.01 to last angle` and `-0.01 to last angle`. These hotkeys manually adjust the angle from your most recent `F3+C` measurement.

For example, at a resolution of 1920x1027, an eye with a wide middle eye slit may require pressing the `+0.01` hotkey. See the [perfect travel document](https://docs.google.com/document/d/1JTMOIiS-Hl6_giEB0IQ5ki7UV-gvUXnNmoxhYoSgEAA/edit#heading=h.agb0mdup7ims) for more detail.

</details>

<details>
<summary><strong>What does the "Display stronghold location" setting mean?</strong></summary>

This setting only changes how the predicted location is presented. It does not affect calculation accuracy.

- **(4, 4)** shows the coordinates of the starter staircase.
- **(8, 8)** shows the `(8, 8)` position in the stronghold chunk.
- **Chunk** shows the stronghold's chunk coordinates.

</details>

<details>
<summary><strong>What is "Standard deviation" in the settings?</strong></summary>

Standard deviation describes how accurately you measure eye angles. A lower value tells the calculator to trust your readings more. Setting it lower than your real measurement error can make the calculator overconfident.

Use **Calibrate standard deviation** in the advanced settings to estimate your value. oxeye guides you through it: you pick how you measure (normal F3+C, zoomed tall resolution with pixel adjustment, or boat eye, preselected from the detected game window), a checklist compares your settings with what it reads from the game (window height, FOV, sensitivity, angle adjustment type, crosshair correction), and every throw is checked as you go. Throws where you moved, looked below the horizon, measured in the wrong view or are far off are rejected with the reason, mismeasurements are flagged as outliers and can be excluded or redone, and the result is only saved after enough throws (about 24) for a precise value. If your errors are offset to one side, it offers to fix the crosshair correction, and it shows how the certainty changes before you save. Accuracy varies with FOV, resolution, mouse sensitivity, and experience, but typical ranges are:

- `0.050-0.200` when measuring in Quake Pro
- `0.020-0.040` when measuring at 30 FOV
- `0.005-0.010` when measuring at 30 FOV with subpixel adjustment

</details>

<details>
<summary><strong>What is "Crosshair correction" in the settings?</strong></summary>

Crosshair correction compensates for crosshair misalignment caused by certain combinations of resolution and in-game settings. If your setup is not listed below, leave the correction at `0`.

- 1440p fullscreen with GUI scale 3: use `0.026`.
- 1440p fullscreen with GUI scale 6/Auto: use `0.104`.

</details>

<details>
<summary><strong>What is "Show angle errors" in the settings?</strong></summary>

Angle errors show how far each measured angle differs from the angle to the predicted stronghold, assuming that prediction is correct.

They can help you practise eye measurement and provide a sanity check during runs. Abnormally large errors may mean that an eye was measured incorrectly or thrown while you were still moving.

</details>

<details>
<summary><strong>What is "Use advanced stronghold statistics" in the settings?</strong></summary>

Advanced stronghold statistics use the existence of other strongholds and the fact that an eye points towards the closest one to improve the probability model. This should remain enabled for almost all users.

</details>

<details>
<summary><strong>What is "Show direction to stronghold" in the settings?</strong></summary>

This setting shows the direction and distance from your current position to the predicted stronghold.

After enabling it, press `F3+C` while looking down to update the direction from your current position. This works in both the Overworld and Nether; in the Nether, you do not need to look down.

The direction is displayed as both a raw angle and a relative angle showing how far left or right to turn.

</details>

<details>
<summary><strong>What does the "Lock calculator" hotkey do?</strong></summary>

The hotkey toggles locked mode. While locked:

- Reset, undo, and subpixel-adjustment hotkeys are disabled.
- **Auto reset when idle for 15 minutes** will not reset the calculator.
- `F3+C` updates the direction and distance from your current location instead of recording another eye throw. Enable **Show direction to stronghold** to display the direction.

</details>

## Project history

Ninjabrain Bot began in November 2020, during the era of Throwpro, when calculated travel was still emerging. Existing calculators used simpler models that were unreliable at long distances, so the first version introduced a probability based approach that accounted for measurement error.

The project initially ran as a Twitch chat bot before becoming the standalone desktop application maintained today. An early example of the calculator being used in a run can be seen [here](https://youtu.be/zK96gjkLTGc?t=880).
