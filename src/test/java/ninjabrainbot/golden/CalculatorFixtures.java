package ninjabrainbot.golden;

import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;

import ninjabrainbot.golden.GoldenCommon.Config;
import ninjabrainbot.golden.GoldenCommon.PlayerSpec;
import ninjabrainbot.golden.GoldenCommon.ThrowSpec;
import ninjabrainbot.golden.GoldenJson.Obj;
import ninjabrainbot.io.preferences.enums.AngleAdjustmentType;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.endereye.MCDimension;
import ninjabrainbot.model.datastate.stronghold.Ring;
import ninjabrainbot.util.Coords;

import static ninjabrainbot.golden.GoldenCommon.*;

public class CalculatorFixtures {

	static final float[] SIGMAS = { 0.1f, 0.1f, 0.05f, 0.03f, 0.02f, 0.01f, 0.005f, 0.2f, 0.3f, 0.5f, 1.0f, 0.001f };
	static final double[] SENS_AUTO = { 0.012727597f, 0.00467673, 0.065292805, 0.5, 1.0, 0.0, 0.3 };
	static final float[] SENS_MANUAL = { 0.4341732f, 0.5f, 1f, 0.1f };

	public static void export(Path dir, double scale) throws IOException {
		write(dir, "calculator_basic.json", "basic", (int) (1000 * scale), 1001);
		write(dir, "calculator_corrections.json", "corrections", (int) (600 * scale), 1002);
		write(dir, "calculator_boat_manual.json", "boat_manual", (int) (500 * scale), 1003);
		write(dir, "calculator_divine.json", "divine", (int) (350 * scale), 1004);
		Obj root = GoldenJson.obj().put("category", "edge");
		root.put("scenarios", edgeCases());
		GoldenJson.write(dir.resolve("calculator_edge.json"), root);
	}

	interface Generator {
		Obj generate(Random r, int id);
	}

	static void write(Path dir, String file, String category, int count, long seed) throws IOException {
		Random r = new Random(seed);
		List<Object> scenarios = GoldenJson.arr();
		for (int i = 0; i < count; i++) {
			Obj o = GoldenJson.obj().put("id", category + "_" + i);
			Obj gen = generate(category, r);
			o.putAll(gen);
			scenarios.add(o);
		}
		GoldenJson.write(dir.resolve(file), GoldenJson.obj().put("category", category).put("seed", seed).put("scenarios", scenarios));
	}

	static Config randomConfig(Random r) {
		Config c = new Config();
		c.sigma = SIGMAS[r.nextInt(SIGMAS.length)];
		c.sigmaAlt = SIGMAS[r.nextInt(SIGMAS.length)];
		c.adv = r.nextDouble() < 0.7;
		c.version = r.nextBoolean() ? McVersion.PRE_119 : McVersion.POST_119;
		return c;
	}

	static int randomThrowCount(Random r) {
		double p = r.nextDouble();
		return p < 0.25 ? 1 : p < 0.6 ? 2 : p < 0.85 ? 3 : 4;
	}

	static double[] firstPosition(Random r, int[] target) {
		double tx = target[0] * 16 + 8, tz = target[1] * 16 + 8;
		double p = r.nextDouble();
		if (p < 0.35)
			return positionNear(r, tx, tz, 40, 400);
		if (p < 0.6)
			return positionNear(r, tx, tz, 400, 2000);
		if (p < 0.75)
			return positionNear(r, tx, tz, 2000, 6000);
		if (p < 0.9)
			return new double[] { round2((r.nextDouble() - 0.5) * 120), round2((r.nextDouble() - 0.5) * 120) };
		return positionNear(r, tx, tz, 5, 60);
	}

	static double[] nextPosition(Random r, double[] prev) {
		double d = 20 + r.nextDouble() * 480;
		double theta = r.nextDouble() * 2 * Math.PI;
		double x = prev[0] + d * StrictMath.cos(theta);
		double z = prev[1] + d * StrictMath.sin(theta);
		if (r.nextDouble() < 0.15) {
			x = snapCorner(r, x);
			z = snapCorner(r, z);
		}
		return new double[] { round2(x), round2(z) };
	}

	static PlayerSpec playerFor(Random r, List<ThrowSpec> specs) {
		ThrowSpec last = specs.get(specs.size() - 1);
		if (r.nextDouble() < 0.75)
			return new PlayerSpec(last.x, last.z, last.yaw);
		PlayerSpec p = new PlayerSpec(round2((r.nextDouble() - 0.5) * 4000), round2((r.nextDouble() - 0.5) * 4000), round2(r.nextDouble() * 720 - 360));
		if (r.nextBoolean()) {
			p.dimension = MCDimension.NETHER;
			p.x = round2(p.x / 8);
			p.z = round2(p.z / 8);
		}
		return p;
	}

	static Obj generate(String category, Random r) {
		Config c = randomConfig(r);
		int[] target;
		if (category.equals("divine")) {
			c.fossil = r.nextInt(16);
			target = r.nextDouble() < 0.8 ? divineTarget(r, c.fossil) : randomStrongholdChunk(r);
		} else {
			target = randomStrongholdChunk(r);
		}
		int n = randomThrowCount(r);
		double trueSigma = TRUE_SIGMAS[r.nextInt(TRUE_SIGMAS.length)];
		double blunder = r.nextDouble() < 0.1 ? 0.3 : 0.0;
		if (category.equals("corrections")) {
			c.crosshair = new double[] { 0, 0, 0.0123, -0.05, 0.5, -1, 0.001 }[r.nextInt(7)];
			c.adjustment = AngleAdjustmentType.values()[r.nextInt(3)];
			c.resolutionHeight = new float[] { 16384, 8192, 2160, 1080, 100, 1 }[r.nextInt(6)];
			c.customAdjustment = new double[] { 0.01, 0.005, 0.1, 0.0003 }[r.nextInt(4)];
		}
		if (category.equals("boat_manual")) {
			c.sigmaBoat = new float[] { 0.001f, 0.0007f, 0.005f, 0.01f, 0.0001f }[r.nextInt(5)];
			c.sigmaManual = new float[] { 0.03f, 0.01f, 0.1f, 0.001f }[r.nextInt(4)];
			c.sensitivityAutomatic = SENS_AUTO[r.nextInt(SENS_AUTO.length)];
			c.sensitivityManual = SENS_MANUAL[r.nextInt(SENS_MANUAL.length)];
		}
		List<ThrowSpec> specs = new ArrayList<>();
		double[] pos = firstPosition(r, target);
		String mode = category.equals("boat_manual") ? new String[] { "manual", "boat", "boat_manual", "mixed" }[r.nextInt(4)] : "normal";
		float boatAngle = 0f;
		if (mode.contains("boat") || mode.equals("mixed"))
			boatAngle = new float[] { 0f, 1.40625f * r.nextInt(100), -0.140625f * r.nextInt(100), 1.40625f * -r.nextInt(100), (float) (r.nextDouble() * 720 - 360) }[r.nextInt(5)];
		for (int i = 0; i < n; i++) {
			if (i > 0)
				pos = nextPosition(r, pos);
			String kind = "normal";
			double x = pos[0], z = pos[1];
			if (category.equals("boat_manual")) {
				kind = mode.equals("mixed") ? new String[] { "manual", "boat", "boat_manual", "normal" }[r.nextInt(4)] : mode;
				if (kind.equals("manual") || kind.equals("boat_manual")) {
					x = Math.floor(x) + 0.5;
					z = Math.floor(z) + 0.5;
				}
			} else if (category.equals("corrections") && r.nextDouble() < 0.3) {
				kind = "normal_alt_std";
			}
			double yaw = noisyYaw(r, x, z, target, trueSigma, blunder);
			ThrowSpec t = new ThrowSpec(kind, x, z, yaw);
			t.pitch = round2(-20 - r.nextDouble() * 40);
			t.y = round2(60 + r.nextDouble() * 20);
			if (t.isBoat()) {
				t.boatAngle = boatAngle;
				double sens = t.isLimited() ? c.sensitivityManual : c.sensitivityAutomatic;
				double pre = sens * (double) 0.6f + (double) 0.2f;
				pre = pre * pre * pre * 8.0D;
				double minInc = pre * 0.15D;
				double exact = yawTo(x, z, target[0] * 16 + 8, target[1] * 16 + 8);
				double q = boatAngle + Math.round((exact - boatAngle) / minInc) * minInc + r.nextGaussian() * minInc * 0.0;
				t.yaw = round2(q);
			}
			if (category.equals("corrections") || category.equals("boat_manual")) {
				int k = r.nextInt(4);
				boolean batch = r.nextBoolean();
				int[] choices = { 1, -1, 2, -3, 5, 1, -1 };
				for (int j = 0; j < k; j++) {
					int s = choices[r.nextInt(choices.length)];
					if (batch)
						t.steps.add(s);
					else
						for (int q = 0; q < Math.abs(s); q++)
							t.steps.add(Integer.signum(s));
				}
				if (!category.equals("corrections") && r.nextDouble() < 0.6)
					t.steps.clear();
			}
			specs.add(t);
		}
		PlayerSpec player = playerFor(r, specs);
		Obj o = calculate(c, specs, player);
		o.put("target_chunk", GoldenJson.arr(target[0], target[1]));
		return o;
	}

	static int[] divineTarget(Random r, int fossil) {
		int angleIndex = -4 + fossil;
		if (angleIndex < 0)
			angleIndex += 16;
		double phi = 2.0 * Math.PI * ((angleIndex + r.nextDouble()) / 16.0) + r.nextInt(3) * 2.0 * Math.PI / 3.0;
		Ring ring = Ring.get(0);
		double rad = ring.innerRadius + r.nextDouble() * (ring.outerRadius - ring.innerRadius);
		return new int[] { (int) Math.round(Coords.getX(rad, phi)), (int) Math.round(Coords.getZ(rad, phi)) };
	}

	// ---- edge cases --------------------------------------------------------------------------

	static List<Object> edgeCases() {
		List<Object> out = GoldenJson.arr();
		int[] id = { 0 };
		java.util.function.BiConsumer<String, Object[]> add = (name, args) -> {
			Config c = (Config) args[0];
			@SuppressWarnings("unchecked")
			List<ThrowSpec> specs = (List<ThrowSpec>) args[1];
			PlayerSpec p = new PlayerSpec(specs.get(specs.size() - 1).x, specs.get(specs.size() - 1).z, specs.get(specs.size() - 1).yaw);
			Obj o = GoldenJson.obj().put("id", "edge_" + id[0]++).put("name", name);
			o.putAll(calculate(c, specs, p));
			out.add(o);
		};
		java.util.function.Function<ThrowSpec[], List<ThrowSpec>> L = a -> new ArrayList<>(java.util.Arrays.asList(a));

		for (boolean adv : new boolean[] { true, false }) {
			for (McVersion v : McVersion.values()) {
				Config c = new Config();
				c.adv = adv;
				c.version = v;
				String tag = adv + "_" + v.name();
				add.accept("identical_two_" + tag, new Object[] { c, L.apply(new ThrowSpec[] { new ThrowSpec("normal", 100.5, -200.25, 33.12), new ThrowSpec("normal", 100.5, -200.25, 33.12) }) });
				add.accept("identical_four_" + tag, new Object[] { c, L.apply(new ThrowSpec[] { new ThrowSpec("normal", -1500.7, 800.3, -120.5), new ThrowSpec("normal", -1500.7, 800.3, -120.5), new ThrowSpec("normal", -1500.7, 800.3, -120.5), new ThrowSpec("normal", -1500.7, 800.3, -120.5) }) });
				add.accept("parallel_rays_" + tag, new Object[] { c, L.apply(new ThrowSpec[] { new ThrowSpec("normal", 0.5, 0.5, 45.0), new ThrowSpec("normal", 300.5, 0.5, 45.0) }) });
				add.accept("antiparallel_rays_" + tag, new Object[] { c, L.apply(new ThrowSpec[] { new ThrowSpec("normal", 500.5, 500.5, 135.0), new ThrowSpec("normal", -500.5, -500.5, -45.0) }) });
				add.accept("same_line_collinear_" + tag, new Object[] { c, L.apply(new ThrowSpec[] { new ThrowSpec("normal", 1000.5, 0.5, 90.0), new ThrowSpec("normal", 1500.5, 0.5, 90.0), new ThrowSpec("normal", 2000.5, 0.5, 90.0) }) });
			}
		}
		double[] angles = { 180, -180, 179.99, -179.99, 180.01, -180.01, 359.99, 360, -360, 540, -540, 540.5, 720, 0, -0.0, 90, -90, 45, 1e-7, 3600.25 };
		for (double a : angles) {
			Config c = new Config();
			add.accept("angle_" + a, new Object[] { c, L.apply(new ThrowSpec[] { new ThrowSpec("normal", 200.5, 150.5, a) }) });
			add.accept("angle_" + a + "_post119_noadv", new Object[] { c2(false, McVersion.POST_119), L.apply(new ThrowSpec[] { new ThrowSpec("normal", -400.5, -30.5, a), new ThrowSpec("normal", -380.5, 200.5, a / 2) }) });
		}
		double[][] origins = { { 0, 0 }, { 0.5, 0.5 }, { 8, 8 }, { -0.0, -0.0 }, { 0.3, 0.7 }, { 10.3, 5.7 }, { -10.7, -5.3 }, { 0.299999, 0.7 } };
		for (double[] o : origins)
			for (double yaw : new double[] { 0, 90, -90, 180, 33.33 })
				add.accept("origin_" + o[0] + "_" + o[1] + "_yaw" + yaw, new Object[] { new Config(), L.apply(new ThrowSpec[] { new ThrowSpec("normal", o[0], o[1], yaw) }) });
		double[][] far = { { 1e5, 1e5 }, { -1e5, 2e5 }, { 3e7, -3e7 }, { 20000.5, 0.5 }, { 12000.5, -12000.5 }, { 9000.5, 100.5 }, { 7000.5, 7000.5 }, { 0.5, -6000.5 } };
		for (double[] f : far)
			for (float sg : new float[] { 0.1f, 0.01f, 0.001f })
				add.accept("far_" + f[0] + "_" + f[1] + "_sigma" + sg, new Object[] { c3(sg), L.apply(new ThrowSpec[] { new ThrowSpec("normal", f[0], f[1], yawTo(f[0], f[1], 0, 0)) }) });
		for (float sg : new float[] { 0.001f, 0.0005f, 1f, 5f, 0.3f }) {
			Config c = c3(sg);
			add.accept("sigma_" + sg + "_two", new Object[] { c, L.apply(new ThrowSpec[] { new ThrowSpec("normal", 100.5, 100.5, yawTo(100.5, 100.5, 1160, 1160)), new ThrowSpec("normal", 400.5, 100.5, yawTo(400.5, 100.5, 1160, 1160)) }) });
		}
		// inconsistent throws (mismeasure), aimed at different strongholds
		add.accept("inconsistent_two", new Object[] { new Config(), L.apply(new ThrowSpec[] { new ThrowSpec("normal", 100.5, 100.5, 0), new ThrowSpec("normal", 100.5, 100.5, 120) }) });
		add.accept("inconsistent_four", new Object[] { new Config(), L.apply(new ThrowSpec[] { new ThrowSpec("normal", 50.5, 50.5, 10), new ThrowSpec("normal", 150.5, 50.5, 80), new ThrowSpec("normal", 250.5, 50.5, -100), new ThrowSpec("normal", 350.5, 50.5, 170) }) });
		// throws pointing away from every ring
		add.accept("pointing_away", new Object[] { new Config(), L.apply(new ThrowSpec[] { new ThrowSpec("normal", 8000.5, 0.5, -90) }) });
		// large correction counts
		ThrowSpec big = new ThrowSpec("normal", 300.5, 300.5, yawTo(300.5, 300.5, 1000, 1000));
		for (int i = 0; i < 100; i++)
			big.steps.add(1);
		add.accept("many_correction_steps", new Object[] { new Config(), L.apply(new ThrowSpec[] { big }) });
		ThrowSpec bigBatch = new ThrowSpec("manual", 300.5, 300.5, yawTo(300.5, 300.5, 1000, 1000));
		bigBatch.steps.add(-1000);
		add.accept("big_batch_correction", new Object[] { new Config(), L.apply(new ThrowSpec[] { bigBatch }) });
		return out;
	}

	static Config c2(boolean adv, McVersion v) {
		Config c = new Config();
		c.adv = adv;
		c.version = v;
		return c;
	}

	static Config c3(float sigma) {
		Config c = new Config();
		c.sigma = sigma;
		return c;
	}

}
