# Java runner for oxeye-seedtest

`SeedtestRunner.java` is a headless front end to the original Ninjabrain Bot calculator. `oxeye-seedtest --java`
compiles it against a temporary checkout of the `java-reference` commit and feeds it the same F3+C strings it gives
oxeye. It is not part of either app and the reference branch is never modified.

Protocol: one JSON request per line on stdin, one JSON answer per line on stdout, in order.

```
{"id": 7, "version": "PRE_119", "sigma": 0.01, "throws": ["/execute in minecraft:overworld run tp @s 812.31 70.00 -433.02 -151.27 -31.60"]}
{"id": 7, "success": true, "x": 68, "z": -130, "weight": 0.4127}
```

Throws go through the app's clipboard path: `F3CData.tryParseF3CString`, `DetailedPlayerPosition`, then
`NormalEnderEyeThrow` with crosshair correction 0. The calculator is `Calculator` with `CalculatorSettings(true,
version)` and `StandardDeviationSettings(sigma, sigma, 0.03, 0.001)`, sigma rounded to `float` like the preference,
and an empty `DivineContext`: the same setup as `src/test/java/ninjabrainbot/golden/` on that branch.

An optional `"corrections": [7, -2]` presses the angle hotkeys after each throw (`ChangeLastAngleAction`, tall resolution
adjustment at 16384).

Running it by hand, from a checkout of `java-reference`:

```sh
mvn -q -DskipTests compile
mvn -q dependency:build-classpath -Dmdep.outputFile=cp.txt
javac -d runner -cp "target/classes:$(cat cp.txt)" /path/to/oxeye/tools/java-runner/SeedtestRunner.java
java -cp "runner:target/classes:$(cat cp.txt)" SeedtestRunner < requests.jsonl
```
