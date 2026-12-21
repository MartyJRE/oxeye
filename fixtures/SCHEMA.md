# Golden fixtures from the Java implementation

Generated from the Java implementation on the `java-reference` branch (commit 96ddfdd) by
`ninjabrainbot.golden.GoldenExporter` (`src/test/java/ninjabrainbot/golden/`), never edited by hand. The Rust tests only read
the committed files, so Java is not needed to run them. To regenerate, check out `java-reference` and run from its root
(needs network the first time for the exec plugin):

```
mvn -q test-compile org.codehaus.mojo:exec-maven-plugin:3.1.0:java \
    -Dexec.mainClass=ninjabrainbot.golden.GoldenExporter -Dexec.classpathScope=test \
    -Dexec.args="<path to this fixtures directory>"
```

Optional: append a section list such as `<path> calculator,prior` to limit sections (`calculator`, `prior` (also writes constants.json),
`sessions`, `misc`, `calibrator`); `-Dgolden.scale=0.1` shrinks scenario counts for quick runs. Output is deterministic
(fixed seeds, `Double.toString`, `Locale.ROOT`) so two runs give identical bytes on the same machine. Math functions
(`sin`, `atan2`, `exp`, `asin`, `pow`) come from the generating JVM, so other machines may differ by a few ulp: compare at 1e-9 relative.

The `java_*.json` files in `crates/oxeye-services/tests/` were produced by small Java programs (`I18nCases`, `ThemeCases`,
`UpdateCheckerCases`) that lived in `crates/oxeye-services/tests/generators/`; they are kept on `java-reference` (see the history before
the Java removal commit).

## Conventions

- Every file is a JSON object whose big arrays have one element per line (except `input/clipboard_inputs.json`, a plain array).
- Numbers: JSON numbers printed by Java `Double.toString` (e.g. `1.0E-4`, `-0.0`). Round-trip exact for f64.
- `*_f32` fields are Java `float` values widened to f64 (e.g. `0.10000000149011612` is `0.1f32`). Cast back with `as f32` if needed.
  Settings sigma/sigma_alt/sigma_manual/sigma_boat are stored as f32 and widened to f64 before use, so the Rust port must do the same
  to match: std = `(0.1f32) as f64`, not `0.1`. Same for `sensitivity_manual`, `resolution_height`, `boat_error`.
- Non-finite doubles appear as the strings `"NaN"`, `"Infinity"`, `"-Infinity"` (only in `parsing.json` and in a few far-away edge scenarios, see below).
- Angles are degrees unless a field name says `_rad`. Horizontal angle (yaw) 0 points to +z, 90 to -x, -90 to +x:
  `yaw = -atan2(dx, dz)` in degrees. Throws store the angle clamped to [-180, 180] with `%360` semantics of Java (`angle %= 360`, sign preserved, then +-360 if beyond +-180).
- Coordinates: `x`/`z` of throws and players are overworld blocks (doubles). Nether positions are blocks in the nether
  (x8 to get overworld). `chunk_x`/`chunk_z` are overworld chunks (blocks / 16, floor). `nether_x/z` of a prediction are `2 * chunk`.
  `four_four_x/z = 16 * chunk + 4`.
- A chunk's stronghold "location" for the math is `16*chunk + 8` blocks for `PRE_119` and `16*chunk` for `POST_119`.
- Enums are Java names: `mc_version` `PRE_119|POST_119`; throw `type` `NORMAL|NORMAL_WITH_ALT_STD|MANUAL|BOAT`;
  `angle_adjustment_type` `SUBPIXEL|TALL|CUSTOM`; result types `NONE|TRIANGULATION|FAILED|BLIND|DIVINE|ALL_ADVANCEMENTS`.
- Top chunk lists are `[chunk_x, chunk_z, weight]` triples in the exact order Java produced (stable sort by weight descending;
  exact ties keep posterior iteration order, so compare tied weights as a set).

## calculator_*.json

`calculator_basic.json`, `calculator_corrections.json`, `calculator_boat_manual.json`, `calculator_divine.json`, `calculator_edge.json`.
`{category, seed, scenarios:[...]}`; each scenario:

- `id`, `name` (edge only), `target_chunk` (the chunk the synthetic throws were aimed at, informational).
- `config`: `sigma_f32, sigma_alt_f32, sigma_manual_f32, sigma_boat_f32` (std settings for NORMAL / NORMAL_WITH_ALT_STD / MANUAL / BOAT throws),
  `adv_statistics` (closest-stronghold condition), `mc_version`, `crosshair_correction` (deg, added to the angle),
  `sensitivity_automatic` (f64, used by boat throws from F3+C), `sensitivity_manual_f32` (boat throws from manual input),
  `angle_adjustment_type`, `resolution_height_f32`, `custom_adjustment` (deg per increment for `CUSTOM`), `fossil_x` (divine fossil x in 0..15 or null).
- `input_throws`: how each throw is built, in order. `kind`: `normal` (`NormalEnderEyeThrow` from a detailed position), `normal_alt_std`
  (same, then `withToggledAltStd`), `manual` (`ManualEnderEyeThrow` from a limited 1.12 position, pitch fixed -31.6),
  `boat` (`BoatEnderEyeThrow` from a detailed position), `boat_manual` (`BoatEnderEyeThrow` from a limited position).
  Fields: `x, z` (overworld blocks), `y`, `pitch` (detailed kinds), `yaw` (raw F3+C angle), `boat_angle` (f32, boat kinds),
  `correction_steps`: a list of increments; each element is one `ChangeLastAngleAction(increments)` executed on the just-added throw
  (e.g. `[3]` is one batch of 3, `[1,1,1]` is three hotkey presses; they differ in float rounding).
- `throws`: resulting Java throws: `type`, `x`, `z`, `angle_without_correction` (after crosshair correction, the `-0.000824*sin((a+45) deg)` term,
  boat rounding and clamping), `correction` (accumulated deg), `correction_increments`, `angle` (= without_correction + correction, used by the posterior),
  `vertical_angle`, `std` (deg, from the settings), `expected_std_next`.
- `player`: the player position used for distance/travel angle: `dimension` (`OVERWORLD|NETHER`), `x, y, z` (in that dimension), `yaw, pitch`.
- `result`: `num_chunks`, `weight_sum` (sum over all posterior chunks), `success` (best weight finite and > 0.0005), `early_return` (Posterior returned no chunks),
  `min_distance` (`Posterior.getMinDistance(tolerance, lastThrow)` keyed by tolerance `"1.0E-4"|"0.001"|"0.01"`, int blocks or null when no chunk exceeds it),
  `best` and `predictions` (top 3): `chunk_x, chunk_z, weight, success, four_four_x/z, nether_x/z, overworld_distance` (int, truncated blocks
  from `player`), `travel_angle`, `travel_angle_diff` (deg), and for `best` also `angle_errors` (per throw, deg),
  `top`: top 20 chunk triples.

Edge scenarios include: identical throws, parallel/antiparallel/collinear rays, angles at +-180/360/540/3600, origin throws, positions up to 3e7 blocks
(early return when `maxDist * sigma > 1000`), sigma extremes, inconsistent throws, 100 and -1000 correction increments.
Failed/contradicting results have all-zero weights (after the Java NaN guard). A few far-away edge scenarios (`far_*`) with advanced statistics still
produce `"NaN"` weights: that is Java behaviour at this commit, see the report.

## prior_ray.json, prior_grid.json, constants.json

- `prior_ray.json` scenarios: `x, z, angle_deg, tolerance_deg, tolerance_rad, mc_version, fossil_x` (inputs of `RayApproximatedPrior`),
  `num_chunks`, `num_nonzero`, `weight_sum`, `first_in_iteration_order`/`last_in_iteration_order` (3 triples each, in Java list order),
  `top` (30 triples sorted by weight desc then x, z asc).
- `prior_grid.json` scenarios: `kind` (`Prior` exact biome snapping, or `ApproximatedPrior`), `center_x, center_z` (chunks), `radius` (chunks),
  `fossil_x`, `probes` (12 `[chunk_x, chunk_z, weight_or_null]`; null = outside the grid), plus the same summary fields; `top` has 20 triples.
- `constants.json`: ring table (`inner_radius`, `outer_radius` and `*_post_snapping` in chunks), `max_chunk`, `max_distance` (`[x, z, getMaxDistance]` blocks),
  `approximated_density` (`[cx, cz, density]`), `cumulative_polar` (`[r_chunks, value]`), and per-fossil `divine` data: `relative_density`,
  `angular_density` (`[phi_rad, density]`, phi in [-5*2pi/64, 2pi) because Java crashes for phi >= 2pi), `closest_coords`
  (`[x, z, r, out_x, out_z]`, nether blocks), `safe`/`highroll` coordinate lists (`DivineResult`, nether blocks).

## information.json, pipeline.json, all_advancements.json (sessions)

Full input pipeline: clipboard strings and hotkeys through `IntegrationTestBuilder`. `{seed, scenarios:[{id, ops, snapshots, ...}]}`.
`ops[i]` is `{op:"set", name, value}` (preference; applied before the first step, no snapshot) or `{op, text?}` with `op` one of
`clipboard` (text = clipboard content), `increment`, `decrement`, `alt_std`, `reset`, `undo`, `redo`, `lock`, `boat`, `mod360`, `toggle_aa`,
`enter_end`, `reset_button`. `snapshots` is aligned to the non-`set` ops (`null` if not recorded; in `information.json` only the last op is recorded).
Preference names: `sigma, sigma_alt, sigma_manual, sigma_boat, sensitivity, sensitivity_manual, crosshair_correction, resolution_height, boat_error,
use_alt_std, use_precise_angle, use_adv_statistics, all_advancements, one_dot_twenty_plus_aa, mc_version, angle_adjustment_type, aa_toggle_type`.
Defaults: see `preferences.json`. Every session also enables all four information message preferences and enters a new world (`enterNewWorld`).
Identical consecutive clipboard strings are ignored by Java (value-equality dedupe).

Snapshot: `result_type`, `locked`, `throws` (as above), `player` (`x_player_dim, z_player_dim, x_overworld, z_overworld, yaw, dimension, y, pitch`) or null,
`calculator` (`success`, `best`, `top` 5 triples) or null, `boat` (`state` `NONE|ERROR|MEASURING|VALID`, `angle` f32 or null, `entering`, `reducing_mod360`),
`blind` or null, `divine` (`fossil_x`, `safe`, `highroll`) or null, `all_advancements` (`mode_enabled`, `has_entered_end`, `structures`: per type
`Spawn|Outpost|Monument|Stronghold|DeepDark|CityQuery|ShulkerTransport|GeneralLocation` null or `{x, z, overworld_distance, travel_angle, travel_angle_diff}`),
`messages`: information messages `{type, severity, message}` (English text, `type` in `MC_VERSION|MISMEASURE|PORTAL_LINKING|COMBINED_CERTAINTY|NEXT_THROW_DIRECTION`;
the numbers in NEXT_THROW_DIRECTION are the left/right distances).

## blind.json

`{nether_x, nether_z, fossil_x, result}`: `Calculator.blind` at that nether position (adv statistics on, PRE_119). `result`: `x, z, highroll_probability,
highroll_threshold, average_distance, avg_distance_derivative, ninetieth_percentile_derivative, improve_direction, improve_distance, opt_highroll_prob`,
`evaluation` (enum name), `evaluation_value_f32`, `evaluation_key`. Blind is also covered with real clipboard input in `pipeline.json`.

## calibrator.json

Scripted `Calibrator` sessions with a mocked key presser (commands are recorded, no keys are sent). Fields: `boat`, `manual`, `mc_version`, `adv_statistics`,
`crosshair_correction`, `true_stronghold_chunk`, `true_sigma`, sensitivities, `steps`, `final_throws`. Each step: `input` (the position fed in; detailed
`{x, y, z, yaw, pitch}` or limited `{x, z, yaw, correction_increments}`; first step only triggers setup), `commands` (Minecraft commands Java would type;
the alpha of `tp` is random in Java and masked as `ALPHA`: the real value is the bearing to the best prediction +- 5 deg, +- boat rounding),
`num_throws`, `ready_to_calibrate`, `stronghold_determined`, `std` (-1 until determined, else the estimate of `getSTD`), `errors` (per-throw angle errors vs the determined chunk, or null),
`best_chunk` (chunk triple from a posterior with sigma 0.2 on the calibrator's throws), `next_tp` (`x, z, pitch` of the next position to teleport to).
The next input position in each script is the previous `next_tp` (x, z). Step `input.x/z` of the "moved" session (`calibrator_5`) is intentionally off by 1 block
at step 3 (Java ignores it and re-issues the tp).

## parsing.json and input/clipboard_inputs.json

`parsing.json`: `{cases:[{text, result, locale_differences?}]}` where `result` is null if every parser rejects the clipboard string, else:
`{kind:"detailed", dimension:"OVERWORLD|NETHER|END|UNKNOWN", x, y, z, yaw, pitch}` (F3+C, values in the player's dimension),
`{kind:"limited", x, z, yaw, correction_increments}` (pre-1.12 manual `x z angle [increments]`; coordinates without a `.` get +0.5),
`{kind:"f3i", x, y, z, fossil_x}` (F3+I `/setblock x y z block`; `fossil_x` is non-null iff 0 <= x,z < 16).
Parser order: F3+C, then manual, then F3+I. Java number quirks that are baked into the expectations: `Double.parseDouble` trims whitespace and accepts
`NaN`, `Infinity`, `1.5f`, `1.5d`, hex floats like `0x1p3`, `+1.5`, `.5`, `5.`, `1e3`; rejects `inf`, `1,5`, `1_000`, non-ASCII digits and `0x10`;
`String.split(" ")` drops trailing empty strings (so one trailing space is accepted, a double space inside is rejected, `\n` at the end is accepted via trimming).
Manual input with exponent but no `.` (e.g. `1e3 2 3`) gets +0.5 added. Unknown dimension names parse with `dimension: UNKNOWN`.
All cases were also run under tr_TR, de_DE, fr_FR, ar_EG, hi_IN, th_TH_TH default locales; results were identical, so `locale_differences` never appears.
The real clipboard reader truncates to 1000 characters before parsing (not covered here).

`input/clipboard_inputs.json`: array of `{input, kind (null when rejected), x, y, z, horizontal_angle, vertical_angle, dimension (lowercase or null)}` for detailed,
`{input, kind, x, z, horizontal_angle, correction_increments}` for limited, `{input, kind, x, y, z}` for f3i. Cases containing NaN/Infinity are omitted (use parsing.json), as is the one F3+I case with a non-ASCII digit (Java `Integer.parseInt` accepts any Unicode decimal digit, Rust does not).

## keys.json

Pure lookup tables `[input, output]`: `key_code_to_native` (`KeyConverter.convertKeyCodeToNativeKeyCode`, java VK -> jnativehook VC, identity if unmapped),
`raw_mac_key_code_to_native` (`convertRawMacKeyCode`), `native_to_java_key_code` (`convertNativeKeyCodeToKeyCode`, null if Java throws).

## theme.json

`configurable_colors` (uid, name, default `0xRRGGBB` as int), `default_serialized`, `default_colors` (map uid -> rgb int, plus `derived_slightly_strong`,
`derived_saturated`, `exit_button_hover`), `round_trips` (300 random themes: colors, `serialized`, `deserialized_colors`), `deserialize` (inputs, including malformed,
-> colors map or null when rejected). Serialization format: for each configurable color in order, the 1-char uid followed by 4 chars encoding the 24-bit RGB as
four 6-bit groups, most significant first, each char = group + 48. Deserialization needs length multiple of 5, non-empty, no repeated uid; chars must be in 48..111;
unknown uids are skipped; unlisted colors keep their default. `derived_*` colors are `parent + (default - default parent)` per channel, clamped to 0..255,
recomputed when the parent changes (`COLOR_STRONG`, uid `b`).

## preferences.json

`preferences`: every preference with `field`, `type` (`int|f32|f64|bool|string|hotkey|choice`), storage `key`, `default`, `min`/`max`, `choices` as `[id, enum]`
(the stored value is the id). Hotkeys store `<key_prefix>_code` and `<key_prefix>_modifier` ints, default -1. `hotkey_upgrades`: result of the settings migration
(`settings_version` 0..2 -> 3) for one stored hotkey code; platform dependent, generated on `upgrade_platform`.

## api/

HTTP API v1 responses of a real `com.sun.net.httpserver.HttpServer` (127.0.0.1, ephemeral port) running `ApiV1HttpHandler`, generated by
`ApiFixtures` (section `api`, reads `pipeline.json`, `information.json` and `all_advancements.json` from the same directory, so regenerate
`sessions` first). Response bodies are exact strings: `org.json` key order is `HashMap` order, numbers are `Double.toString` minus a trailing `.0`.

- `queries.json`: `{version, scenarios:[{id, source, ops, steps:[{step, responses}]}]}`. `ops` is replayed like in the session fixtures
  (plus a `set` op for preferences). `step` counts the non-`set` ops; `responses` maps `stronghold|all-advancements|blind|divine|boat|information-messages`
  to the body of `GET /api/v1/<name>` after that step. `source` is the session file, or `handcrafted` for the blind/divine/boat sessions in `ApiFixtures.handcrafted()`.
  Scenarios from `information.json` only record the last step.
- `http.json`: `{version, requests:[{method, path, status, headers, body}]}` for routing edge cases (400 for unknown or malformed paths, 404 with an HTML body outside
  `/api/v1`, any method accepted, query strings ignored). `headers` has the interesting response headers (`null` when absent).
- `sse.json`: `{scenarios:[{id, query, status, content_type, source_id, ops, events}]}`. The client subscribes to `/api/v1/<query>/events` before the ops run;
  `events` are the `data:` payloads received, in order (the initial event first). An event is only sent when the domain model was modified and the query's
  output changed.
