package ninjabrainbot.golden;

import java.util.ArrayList;
import java.util.List;
import java.util.Random;

import ninjabrainbot.event.IReadOnlyList;
import ninjabrainbot.event.ObservableField;
import ninjabrainbot.golden.GoldenJson.Obj;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.UnsavedPreferences;
import ninjabrainbot.io.preferences.enums.AngleAdjustmentType;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.actions.endereye.ChangeLastAngleAction;
import ninjabrainbot.model.datastate.calculator.Calculator;
import ninjabrainbot.model.datastate.calculator.CalculatorResult;
import ninjabrainbot.model.datastate.common.DetachedDomainModel;
import ninjabrainbot.model.datastate.common.DetailedPlayerPosition;
import ninjabrainbot.model.datastate.common.IPlayerPosition;
import ninjabrainbot.model.datastate.common.LimitedPlayerPosition;
import ninjabrainbot.model.datastate.divine.DivineContext;
import ninjabrainbot.model.datastate.divine.Fossil;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.MCDimension;
import ninjabrainbot.model.datastate.endereye.ManualEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.NormalEnderEyeThrow;
import ninjabrainbot.model.datastate.highprecision.BoatEnderEyeThrow;
import ninjabrainbot.model.datastate.statistics.Posterior;
import ninjabrainbot.model.datastate.stronghold.Chunk;
import ninjabrainbot.model.datastate.stronghold.ChunkPrediction;
import ninjabrainbot.model.datastate.stronghold.Ring;
import ninjabrainbot.model.domainmodel.ListComponent;
import ninjabrainbot.model.environmentstate.CalculatorSettings;
import ninjabrainbot.model.environmentstate.StandardDeviationSettings;

public class GoldenCommon {

	// ---- specs -------------------------------------------------------------------------------

	public static class ThrowSpec {
		public String kind = "normal"; // normal, normal_alt_std, manual, boat, boat_manual
		public double x, y = 70, z, yaw, pitch = -31.43;
		public float boatAngle = 0f;
		public List<Integer> steps = new ArrayList<>();

		public ThrowSpec(String kind, double x, double z, double yaw) {
			this.kind = kind;
			this.x = x;
			this.z = z;
			this.yaw = yaw;
		}

		public boolean isBoat() {
			return kind.startsWith("boat");
		}

		public boolean isLimited() {
			return kind.equals("manual") || kind.equals("boat_manual");
		}

		public Obj toJson() {
			Obj o = GoldenJson.obj().put("kind", kind).put("x", x);
			if (!isLimited())
				o.put("y", y);
			o.put("z", z).put("yaw", yaw);
			if (!isLimited())
				o.put("pitch", pitch);
			if (isBoat())
				o.put("boat_angle", boatAngle);
			o.put("correction_steps", new ArrayList<Object>(steps));
			return o;
		}
	}

	public static class Config {
		public float sigma = 0.1f, sigmaAlt = 0.1f, sigmaManual = 0.03f, sigmaBoat = 0.001f;
		public boolean adv = true;
		public McVersion version = McVersion.PRE_119;
		public double crosshair = 0;
		public double sensitivityAutomatic = 0.012727597f;
		public float sensitivityManual = 0.4341732f;
		public AngleAdjustmentType adjustment = AngleAdjustmentType.SUBPIXEL;
		public float resolutionHeight = 16384;
		public double customAdjustment = 0.01;
		public Integer fossil = null;
	}

	public static class PlayerSpec {
		public double x, y = 70, z, yaw, pitch = -31;
		public MCDimension dimension = MCDimension.OVERWORLD;

		public PlayerSpec(double x, double z, double yaw) {
			this.x = x;
			this.z = z;
			this.yaw = yaw;
		}

		IPlayerPosition build() {
			return new DetailedPlayerPosition(x, y, z, yaw, pitch, dimension);
		}
	}

	// ---- shared state ------------------------------------------------------------------------

	public static final NinjabrainBotPreferences prefs = new NinjabrainBotPreferences(new UnsavedPreferences());

	public static void apply(Config c) {
		prefs.sigma.set(c.sigma);
		prefs.sigmaAlt.set(c.sigmaAlt);
		prefs.sigmaManual.set(c.sigmaManual);
		prefs.sigmaBoat.set(c.sigmaBoat);
		prefs.useAdvStatistics.set(c.adv);
		prefs.mcVersion.set(c.version);
		prefs.crosshairCorrection.set(c.crosshair);
		prefs.sensitivityAutomatic.set(c.sensitivityAutomatic);
		prefs.sensitivityManual.set(c.sensitivityManual);
		prefs.angleAdjustmentType.set(c.adjustment);
		prefs.resolutionHeight.set(c.resolutionHeight);
		prefs.customAdjustment.set(c.customAdjustment);
	}

	public static Obj configJson(Config c) {
		return GoldenJson.obj()
				.put("sigma_f32", prefs.sigma.get()).put("sigma_alt_f32", prefs.sigmaAlt.get())
				.put("sigma_manual_f32", prefs.sigmaManual.get()).put("sigma_boat_f32", prefs.sigmaBoat.get())
				.put("adv_statistics", c.adv).put("mc_version", c.version.name())
				.put("crosshair_correction", prefs.crosshairCorrection.get())
				.put("sensitivity_automatic", prefs.sensitivityAutomatic.get())
				.put("sensitivity_manual_f32", prefs.sensitivityManual.get())
				.put("angle_adjustment_type", c.adjustment.name())
				.put("resolution_height_f32", prefs.resolutionHeight.get())
				.put("custom_adjustment", prefs.customAdjustment.get())
				.put("fossil_x", c.fossil);
	}

	public static StandardDeviationSettings stdSettings() {
		return new StandardDeviationSettings(prefs.sigma.get(), prefs.sigmaAlt.get(), prefs.sigmaManual.get(), prefs.sigmaBoat.get());
	}

	public static DivineContext divine(Integer fossilX) {
		DivineContext d = new DivineContext(new DetachedDomainModel());
		if (fossilX != null)
			d.fossil.set(new Fossil(fossilX));
		return d;
	}

	// ---- throws ------------------------------------------------------------------------------

	public static ListComponent<IEnderEyeThrow> buildThrows(List<ThrowSpec> specs) {
		ListComponent<IEnderEyeThrow> list = new ListComponent<>("throws", new DetachedDomainModel(), 100);
		ObservableField<Boolean> locked = new ObservableField<>(false);
		for (ThrowSpec s : specs) {
			IEnderEyeThrow t;
			switch (s.kind) {
				case "manual":
					t = new ManualEnderEyeThrow(new LimitedPlayerPosition(s.x, s.z, s.yaw, 0), prefs.crosshairCorrection.get());
					break;
				case "boat":
					t = new BoatEnderEyeThrow(new DetailedPlayerPosition(s.x, s.y, s.z, s.yaw, s.pitch, MCDimension.OVERWORLD), prefs, s.boatAngle);
					break;
				case "boat_manual":
					t = new BoatEnderEyeThrow(new LimitedPlayerPosition(s.x, s.z, s.yaw, 0), prefs, s.boatAngle);
					break;
				default:
					t = new NormalEnderEyeThrow(new DetailedPlayerPosition(s.x, s.y, s.z, s.yaw, s.pitch, MCDimension.OVERWORLD), prefs.crosshairCorrection.get());
			}
			list.add(t);
			if (s.kind.equals("normal_alt_std"))
				list.replace(t, t.withToggledAltStd());
			for (int step : s.steps)
				new ChangeLastAngleAction(list, locked, prefs, step).execute();
		}
		return list;
	}

	public static Obj throwJson(IEnderEyeThrow t, StandardDeviationSettings sds) {
		return GoldenJson.obj().put("type", t.getType().name()).put("x", t.xInOverworld()).put("z", t.zInOverworld())
				.put("angle_without_correction", t.horizontalAngleWithoutCorrection()).put("correction", t.correction())
				.put("correction_increments", t.correctionIncrements()).put("angle", t.horizontalAngle())
				.put("vertical_angle", t.verticalAngle()).put("std", t.getStandardDeviation(sds))
				.put("expected_std_next", t.getExpectedStandardDeviationForNextEnderEyeThrow(sds));
	}

	// ---- calculator --------------------------------------------------------------------------

	public static Obj calculate(Config c, List<ThrowSpec> specs, PlayerSpec player) {
		apply(c);
		ListComponent<IEnderEyeThrow> list = buildThrows(specs);
		StandardDeviationSettings sds = stdSettings();
		Calculator calculator = new Calculator(new CalculatorSettings(c.adv, c.version), sds);
		DivineContext div = divine(c.fossil);
		IReadOnlyList<IEnderEyeThrow> throwsRo = list.get();
		Posterior posterior = calculator.getPosterior(throwsRo, div);

		Obj o = GoldenJson.obj().put("config", configJson(c));
		List<Object> throwsJson = GoldenJson.arr();
		List<Object> specJson = GoldenJson.arr();
		for (int i = 0; i < specs.size(); i++) {
			specJson.add(specs.get(i).toJson());
			throwsJson.add(throwJson(throwsRo.get(i), sds));
		}
		o.put("input_throws", specJson);
		o.put("throws", throwsJson);
		o.put("player", GoldenJson.obj().put("dimension", player.dimension.name()).put("x", player.x).put("y", player.y)
				.put("z", player.z).put("yaw", player.yaw).put("pitch", player.pitch));
		o.put("result", resultJson(posterior, throwsRo, player.build(), c.version));
		return o;
	}

	public static Obj resultJson(Posterior posterior, IReadOnlyList<IEnderEyeThrow> throwsRo, IPlayerPosition player, McVersion version) {
		IEnderEyeThrow last = throwsRo.get(throwsRo.size() - 1);
		List<Chunk> all = posterior.getChunks();
		double sum = 0;
		for (Chunk ch : all)
			sum += ch.weight;
		int n = all.size();
		Obj minDist = GoldenJson.obj();
		for (double tol : new double[] { 0.0001, 0.001, 0.01 }) {
			Object d;
			try {
				d = (int) posterior.getMinDistance(tol, last);
			} catch (NullPointerException e) {
				d = null;
			}
			minDist.put(Double.toString(tol), d);
		}
		CalculatorResult result = new CalculatorResult(posterior, throwsRo, new ObservableField<>(player), 20, version);
		Obj o = GoldenJson.obj().put("num_chunks", n).put("weight_sum", sum).put("success", result.success())
				.put("early_return", n == 0).put("min_distance", minDist);
		o.put("best", predictionJson(result.getBestPrediction(), throwsRo, true));
		List<Object> top = GoldenJson.arr();
		for (Chunk ch : result.getTopChunks()) {
			if (top.size() >= 20)
				break;
			top.add(GoldenJson.arr(ch.x, ch.z, ch.weight));
		}
		o.put("top", top);
		List<Object> preds = GoldenJson.arr();
		for (ChunkPrediction p : result.getTopPredictions()) {
			if (preds.size() >= 3)
				break;
			preds.add(predictionJson(p, throwsRo, false));
		}
		o.put("predictions", preds);
		result.dispose();
		return o;
	}

	public static Obj predictionJson(ChunkPrediction p, IReadOnlyList<IEnderEyeThrow> throwsRo, boolean includeErrors) {
		Obj o = GoldenJson.obj().put("chunk_x", p.chunk.x).put("chunk_z", p.chunk.z).put("weight", p.chunk.weight)
				.put("success", p.success).put("four_four_x", p.xInOverworld()).put("four_four_z", p.zInOverworld())
				.put("nether_x", p.xInNether()).put("nether_z", p.zInNether())
				.put("overworld_distance", p.getOverworldDistance()).put("travel_angle", p.getTravelAngle())
				.put("travel_angle_diff", p.getTravelAngleDiff());
		if (includeErrors)
			o.put("angle_errors", p.getAngleErrors(throwsRo));
		return o;
	}

	// ---- random generation -------------------------------------------------------------------

	public static double round2(double v) {
		return Math.round(v * 100.0) / 100.0;
	}

	public static double yawTo(double px, double pz, double tx, double tz) {
		return -180.0 / Math.PI * StrictMath.atan2(tx - px, tz - pz);
	}

	public static int[] randomStrongholdChunk(Random r) {
		int[] weights = { 3, 6, 10, 15, 21, 28, 36, 9 };
		int pick = r.nextInt(128);
		int ring = 0;
		while (pick >= weights[ring]) {
			pick -= weights[ring];
			ring++;
		}
		Ring ringObj = Ring.get(ring);
		double rad = ringObj.innerRadius + r.nextDouble() * (ringObj.outerRadius - ringObj.innerRadius);
		double phi = r.nextDouble() * 2 * Math.PI;
		return new int[] { (int) Math.round(rad * StrictMath.cos(phi)), (int) Math.round(rad * StrictMath.sin(phi)) };
	}

	public static double snapCorner(Random r, double v) {
		return Math.floor(v) + (r.nextBoolean() ? 0.3 : 0.7);
	}

	/**
	 * Position at a distance class from the target (block coords of the 8,8 corner of the target chunk).
	 */
	public static double[] positionNear(Random r, double tx, double tz, double minD, double maxD) {
		double d = minD + r.nextDouble() * (maxD - minD);
		double theta = r.nextDouble() * 2 * Math.PI;
		double x = tx + d * StrictMath.cos(theta);
		double z = tz + d * StrictMath.sin(theta);
		if (r.nextDouble() < 0.15) {
			x = snapCorner(r, x);
			z = snapCorner(r, z);
		}
		return new double[] { round2(x), round2(z) };
	}

	public static final double[] TRUE_SIGMAS = { 0.01, 0.03, 0.06, 0.1, 0.15 };

	public static double noisyYaw(Random r, double px, double pz, int[] target, double trueSigma, double blunderProbability) {
		double yaw = yawTo(px, pz, target[0] * 16 + 8, target[1] * 16 + 8);
		yaw += r.nextGaussian() * trueSigma;
		if (r.nextDouble() < blunderProbability)
			yaw += (r.nextBoolean() ? 1 : -1) * (1 + r.nextDouble() * 4);
		return round2(yaw);
	}

	public static int pickIndex(Random r, int n) {
		return r.nextInt(n);
	}

}
