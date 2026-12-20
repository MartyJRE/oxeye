package ninjabrainbot.golden;

import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Locale;

import ninjabrainbot.util.Logger;

/**
 * Writes deterministic JSON fixtures ("golden files") from the Java implementation, to be replayed by the Rust port.
 * Usage: GoldenExporter [outputDir] [only,comma,separated,sections]. Not part of the test suite.
 */
public class GoldenExporter {

	public static void main(String[] args) throws Exception {
		Locale.setDefault(Locale.ROOT);
		Logger.enabled = false;
		System.setProperty("java.awt.headless", "true");
		Path dir = Paths.get(args.length > 0 ? args[0] : "rust/fixtures");
		String only = args.length > 1 ? "," + args[1] + "," : null;
		double scale = Double.parseDouble(System.getProperty("golden.scale", "1.0"));

		long t0 = System.currentTimeMillis();
		if (run(only, "calculator"))
			timed("calculator", () -> CalculatorFixtures.export(dir, scale));
		if (run(only, "prior")) {
			timed("prior", () -> PriorFixtures.export(dir, scale));
			timed("constants", () -> PriorFixtures.exportConstants(dir));
		}
		if (run(only, "sessions"))
			timed("sessions", () -> SessionFixtures.export(dir, scale));
		if (run(only, "misc")) {
			timed("parsing", () -> MiscFixtures.exportParsing(dir));
			timed("keys", () -> MiscFixtures.exportKeys(dir));
			timed("theme", () -> MiscFixtures.exportTheme(dir));
			timed("preferences", () -> MiscFixtures.exportPreferences(dir));
		}
		if (run(only, "api"))
			timed("api", () -> ApiFixtures.export(dir, scale));
		if (run(only, "calibrator"))
			timed("calibrator", () -> CalibratorFixtures.export(dir, scale));
		System.out.println("done in " + (System.currentTimeMillis() - t0) / 1000 + "s");
		System.exit(0);
	}

	interface Task {
		void run() throws Exception;
	}

	static boolean run(String only, String name) {
		return only == null || only.contains("," + name + ",");
	}

	static void timed(String name, Task task) throws Exception {
		long t0 = System.currentTimeMillis();
		task.run();
		System.out.println(name + ": " + (System.currentTimeMillis() - t0) / 1000.0 + "s");
	}

}
