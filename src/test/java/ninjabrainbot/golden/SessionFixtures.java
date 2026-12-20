package ninjabrainbot.golden;

import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Random;

import ninjabrainbot.golden.GoldenJson.Obj;
import ninjabrainbot.integrationtests.IntegrationTestBuilder;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.enums.AllAdvancementsToggleType;
import ninjabrainbot.io.preferences.enums.AngleAdjustmentType;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.IDataState;
import ninjabrainbot.model.datastate.alladvancements.AllAdvancementsStructureType;
import ninjabrainbot.model.datastate.blind.BlindPosition;
import ninjabrainbot.model.datastate.blind.BlindResult;
import ninjabrainbot.model.datastate.calculator.Calculator;
import ninjabrainbot.model.datastate.calculator.ICalculatorResult;
import ninjabrainbot.model.datastate.common.IDetailedPlayerPosition;
import ninjabrainbot.model.datastate.common.IPlayerPosition;
import ninjabrainbot.model.datastate.common.StructureInformation;
import ninjabrainbot.model.datastate.divine.DivineContext;
import ninjabrainbot.model.datastate.divine.DivineResult;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.stronghold.Chunk;
import ninjabrainbot.model.datastate.stronghold.Ring;
import ninjabrainbot.model.environmentstate.CalculatorSettings;
import ninjabrainbot.model.information.InformationMessage;
import ninjabrainbot.model.information.InformationMessageList;

import static ninjabrainbot.golden.GoldenCommon.*;

/**
 * Scripted sessions driven through the real input pipeline (clipboard strings, hotkeys), with a state snapshot after each step.
 */
public class SessionFixtures {

	// ---- runner ------------------------------------------------------------------------------

	static class Session {
		final IntegrationTestBuilder b = new IntegrationTestBuilder();
		final InformationMessageList messages;
		final List<Object> ops = GoldenJson.arr();
		final List<Object> snapshots = GoldenJson.arr();

		Session() {
			messages = b.createInformationMessageList();
			b.enterNewWorld();
			b.preferences.informationMismeasureEnabled.set(true);
			b.preferences.informationDirectionHelpEnabled.set(true);
			b.preferences.informationCombinedCertaintyEnabled.set(true);
			b.preferences.informationPortalLinkingEnabled.set(true);
		}

		Session setting(String name, Object value) {
			ops.add(GoldenJson.obj().put("op", "set").put("name", name).put("value", value));
			setPref(b.preferences, name, value);
			return this;
		}

		void op(String op, String arg, boolean snapshot) {
			ops.add(arg == null ? GoldenJson.obj().put("op", op) : GoldenJson.obj().put("op", op).put("text", arg));
			NinjabrainBotPreferences p = b.preferences;
			switch (op) {
				case "clipboard": b.setClipboard(arg); break;
				case "increment": b.triggerHotkey(p.hotkeyIncrement); break;
				case "decrement": b.triggerHotkey(p.hotkeyDecrement); break;
				case "alt_std": b.triggerHotkey(p.hotkeyAltStd); break;
				case "reset": b.triggerHotkey(p.hotkeyReset); break;
				case "undo": b.triggerHotkey(p.hotkeyUndo); break;
				case "redo": b.triggerHotkey(p.hotkeyRedo); break;
				case "lock": b.triggerHotkey(p.hotkeyLock); break;
				case "boat": b.triggerHotkey(p.hotkeyBoat); break;
				case "mod360": b.triggerHotkey(p.hotkeyMod360); break;
				case "toggle_aa": b.triggerHotkey(p.hotkeyToggleAllAdvancementsMode); break;
				case "enter_end": b.enterEnd(); break;
				case "reset_button": b.resetCalculator(); break;
				default: throw new IllegalArgumentException(op);
			}
			snapshots.add(snapshot ? snapshot(b, messages) : null);
		}

		Obj finish(String id) {
			return GoldenJson.obj().put("id", id).put("ops", ops).put("snapshots", snapshots);
		}
	}

	static void setPref(NinjabrainBotPreferences p, String name, Object v) {
		switch (name) {
			case "sigma": p.sigma.set(((Number) v).floatValue()); break;
			case "sigma_alt": p.sigmaAlt.set(((Number) v).floatValue()); break;
			case "sigma_manual": p.sigmaManual.set(((Number) v).floatValue()); break;
			case "sigma_boat": p.sigmaBoat.set(((Number) v).floatValue()); break;
			case "sensitivity": p.sensitivityAutomatic.set(((Number) v).doubleValue()); break;
			case "sensitivity_manual": p.sensitivityManual.set(((Number) v).floatValue()); break;
			case "crosshair_correction": p.crosshairCorrection.set(((Number) v).doubleValue()); break;
			case "resolution_height": p.resolutionHeight.set(((Number) v).floatValue()); break;
			case "boat_error": p.boatErrorLimit.set(((Number) v).floatValue()); break;
			case "use_alt_std": p.useAltStd.set((Boolean) v); break;
			case "use_precise_angle": p.usePreciseAngle.set((Boolean) v); break;
			case "use_adv_statistics": p.useAdvStatistics.set((Boolean) v); break;
			case "all_advancements": p.allAdvancements.set((Boolean) v); break;
			case "one_dot_twenty_plus_aa": p.oneDotTwentyPlusAA.set((Boolean) v); break;
			case "mc_version": p.mcVersion.set(McVersion.valueOf((String) v)); break;
			case "angle_adjustment_type": p.angleAdjustmentType.set(AngleAdjustmentType.valueOf((String) v)); break;
			case "aa_toggle_type": p.allAdvancementsToggleType.set(AllAdvancementsToggleType.valueOf((String) v)); break;
			default: throw new IllegalArgumentException(name);
		}
	}

	// ---- snapshot ----------------------------------------------------------------------------

	static Obj snapshot(IntegrationTestBuilder b, InformationMessageList messages) {
		IDataState ds = b.dataState;
		Obj o = GoldenJson.obj();
		o.put("result_type", ds.resultType().get().name()).put("locked", ds.locked().get());
		List<Object> throwsJson = GoldenJson.arr();
		for (IEnderEyeThrow t : ds.getThrowList())
			throwsJson.add(throwJson(t, b.environmentState.standardDeviationSettings().get()));
		o.put("throws", throwsJson);
		IPlayerPosition pp = ds.playerPosition().get();
		if (pp == null) {
			o.put("player", null);
		} else {
			Obj p = GoldenJson.obj().put("x_player_dim", pp.xInPlayerDimension()).put("z_player_dim", pp.zInPlayerDimension())
					.put("x_overworld", pp.xInOverworld()).put("z_overworld", pp.zInOverworld()).put("yaw", pp.horizontalAngle())
					.put("dimension", pp.isInOverworld() ? "OVERWORLD" : pp.isInNether() ? "NETHER" : "END");
			if (pp instanceof IDetailedPlayerPosition)
				p.put("y", ((IDetailedPlayerPosition) pp).yInPlayerDimension()).put("pitch", ((IDetailedPlayerPosition) pp).verticalAngle());
			o.put("player", p);
		}
		ICalculatorResult cr = ds.calculatorResult().get();
		if (cr == null) {
			o.put("calculator", null);
		} else {
			List<Object> top = GoldenJson.arr();
			for (Chunk c : cr.getTopChunks()) {
				if (top.size() >= 5)
					break;
				top.add(GoldenJson.arr(c.x, c.z, c.weight));
			}
			o.put("calculator", GoldenJson.obj().put("success", cr.success()).put("best", predictionJson(cr.getBestPrediction(), ds.getThrowList(), true)).put("top", top));
		}
		o.put("boat", GoldenJson.obj().put("state", ds.boatDataState().boatState().get().name()).put("angle", ds.boatDataState().boatAngle().get())
				.put("entering", ds.boatDataState().enteringBoat().get()).put("reducing_mod360", ds.boatDataState().reducingModulo360().get()));
		BlindResult br = ds.blindResult().get();
		o.put("blind", br == null ? null : blindJson(br));
		DivineResult dr = ds.divineResult().get();
		if (dr == null) {
			o.put("divine", null);
		} else {
			List<Object> safe = GoldenJson.arr(), highroll = GoldenJson.arr();
			for (int i = 0; i < dr.safe.length; i++) {
				safe.add(GoldenJson.arr(dr.safe[i].x, dr.safe[i].z));
				highroll.add(GoldenJson.arr(dr.highroll[i].x, dr.highroll[i].z));
			}
			o.put("divine", GoldenJson.obj().put("fossil_x", dr.fossil.x).put("safe", safe).put("highroll", highroll));
		}
		Obj aa = GoldenJson.obj().put("mode_enabled", ds.allAdvancementsDataState().allAdvancementsModeEnabled().get())
				.put("has_entered_end", ds.allAdvancementsDataState().hasEnteredEnd().get());
		Obj structures = GoldenJson.obj();
		for (AllAdvancementsStructureType type : AllAdvancementsStructureType.values()) {
			StructureInformation si = ds.allAdvancementsDataState().getStructureInformation(type).get();
			structures.put(type.name(), si == null ? null : GoldenJson.obj().put("x", si.xInOverworld()).put("z", si.zInOverworld())
					.put("overworld_distance", si.getOverworldDistance()).put("travel_angle", si.getTravelAngle()).put("travel_angle_diff", si.getTravelAngleDiff()));
		}
		o.put("all_advancements", aa.put("structures", structures));
		List<Object> msgs = GoldenJson.arr();
		for (InformationMessage m : messages)
			msgs.add(GoldenJson.obj().put("type", m.type).put("severity", m.severity.name()).put("message", m.message));
		o.put("messages", msgs);
		return o;
	}

	static Obj blindJson(BlindResult br) {
		return GoldenJson.obj().put("x", br.x).put("z", br.z).put("highroll_probability", br.highrollProbability)
				.put("highroll_threshold", br.highrollThreshold).put("average_distance", br.averageDistance)
				.put("avg_distance_derivative", br.avgDistanceDerivative).put("ninetieth_percentile_derivative", br.ninetiethPercentileDerivative)
				.put("improve_direction", br.improveDirection).put("improve_distance", br.improveDistance).put("opt_highroll_prob", br.optHighrollProb)
				.put("evaluation", br.evaluationEnum.name()).put("evaluation_value_f32", br.evaluation().fst).put("evaluation_key", br.evaluation().snd);
	}

	// ---- clipboard strings -------------------------------------------------------------------

	static String f3c(String dim, double x, double y, double z, double yaw, double pitch) {
		return String.format(Locale.ROOT, "/execute in minecraft:%s run tp @s %.2f %.2f %.2f %.2f %.2f", dim, x, y, z, yaw, pitch);
	}

	static String throwString(Random r, double[] pos, double yaw) {
		return f3c("overworld", pos[0], round2(64 + r.nextDouble() * 20), pos[1], yaw, round2(-20 - r.nextDouble() * 50));
	}

	// ---- exports -----------------------------------------------------------------------------

	public static void export(Path dir, double scale) throws IOException {
		exportInformation(dir, (int) (300 * scale));
		exportPipeline(dir, (int) (80 * scale));
		exportBlind(dir, (int) (300 * scale));
		exportAllAdvancements(dir, (int) (250 * scale));
	}

	static void exportInformation(Path dir, int count) throws IOException {
		Random r = new Random(3001);
		List<Object> out = GoldenJson.arr();
		Session s = null;
		for (int i = 0; i < count; i++) {
			// a fresh session per scenario keeps scenarios independent
			s = new Session();
			float sigma = new float[] { 0.1f, 0.05f, 0.03f, 0.01f, 0.005f, 0.2f }[r.nextInt(6)];
			s.setting("sigma", sigma);
			s.setting("sigma_manual", 0.03f);
			if (r.nextBoolean())
				s.setting("mc_version", "POST_119");
			if (r.nextDouble() < 0.3)
				s.setting("use_adv_statistics", false);
			int[] target = randomStrongholdChunk(r);
			double[] pos = r.nextDouble() < 0.5 ? positionNear(r, target[0] * 16 + 8, target[1] * 16 + 8, 20, 250) : CalculatorFixtures.firstPosition(r, target);
			int n = 1 + r.nextInt(3);
			double sd = TRUE_SIGMAS[r.nextInt(TRUE_SIGMAS.length)];
			double blunder = r.nextDouble() < 0.25 ? 0.5 : 0;
			for (int k = 0; k < n; k++) {
				if (k > 0)
					pos = CalculatorFixtures.nextPosition(r, pos);
				s.op("clipboard", throwString(r, pos, noisyYaw(r, pos[0], pos[1], target, sd, blunder)), k == n - 1);
				if (r.nextDouble() < 0.2)
					s.op(r.nextBoolean() ? "increment" : "decrement", null, k == n - 1);
			}
			out.add(s.finish("info_" + i).put("target_chunk", GoldenJson.arr(target[0], target[1])));
		}
		GoldenJson.write(dir.resolve("information.json"), GoldenJson.obj().put("seed", 3001).put("scenarios", out));
	}

	static void exportPipeline(Path dir, int count) throws IOException {
		Random r = new Random(3002);
		List<Object> out = GoldenJson.arr();
		for (int i = 0; i < count; i++) {
			Session s = new Session();
			boolean boat = r.nextDouble() < 0.35;
			if (boat) {
				s.setting("use_precise_angle", true);
				s.setting("sigma_boat", 0.001f);
				s.setting("sensitivity", new double[] { 0.012727597f, 0.065292805, 0.5 }[r.nextInt(3)]);
			}
			if (r.nextDouble() < 0.5)
				s.setting("use_alt_std", true);
			if (r.nextDouble() < 0.3)
				s.setting("mc_version", "POST_119");
			if (r.nextDouble() < 0.3)
				s.setting("crosshair_correction", new double[] { 0.0123, -0.05, 0.3 }[r.nextInt(3)]);
			if (r.nextDouble() < 0.3)
				s.setting("angle_adjustment_type", r.nextBoolean() ? "TALL" : "CUSTOM");
			s.setting("sigma", new float[] { 0.1f, 0.03f, 0.01f }[r.nextInt(3)]);
			int[] target = randomStrongholdChunk(r);
			double[] pos = CalculatorFixtures.firstPosition(r, target);
			double sd = TRUE_SIGMAS[r.nextInt(TRUE_SIGMAS.length)];
			int steps = 6 + r.nextInt(14);
			for (int k = 0; k < steps; k++) {
				double p = r.nextDouble();
				if (p < 0.34) {
					pos = k == 0 ? pos : CalculatorFixtures.nextPosition(r, pos);
					s.op("clipboard", throwString(r, pos, noisyYaw(r, pos[0], pos[1], target, sd, 0.05)), true);
				} else if (p < 0.40) {
					s.op("clipboard", f3c("the_nether", round2(pos[0] / 8), 70, round2(pos[1] / 8), round2(r.nextDouble() * 360 - 180), 10), true);
				} else if (p < 0.43) {
					s.op("clipboard", f3c("the_end", round2(r.nextDouble() * 100), 70, round2(r.nextDouble() * 100), 12.5, -10), true);
				} else if (p < 0.47) {
					s.op("clipboard", String.format(Locale.ROOT, "%.2f %.2f %.2f %d", Math.floor(pos[0]) + 0.5, Math.floor(pos[1]) + 0.5, noisyYaw(r, pos[0], pos[1], target, sd, 0), r.nextInt(5) - 2), true);
				} else if (p < 0.52) {
					s.op("clipboard", String.format(Locale.ROOT, "/setblock %d 70 %d minecraft:chest", r.nextInt(24) - 4, r.nextInt(24) - 4), true);
				} else if (p < 0.58) {
					s.op("clipboard", f3c("overworld", pos[0], 70, pos[1], round2(1.40625 * (r.nextInt(100) - 50)), 90), true);
				} else {
					String[] hk = { "increment", "increment", "decrement", "alt_std", "undo", "redo", "lock", "lock", "boat", "mod360", "reset", "reset_button" };
					s.op(hk[r.nextInt(hk.length)], null, true);
				}
			}
			out.add(s.finish("pipeline_" + i));
		}
		GoldenJson.write(dir.resolve("pipeline.json"), GoldenJson.obj().put("seed", 3002).put("scenarios", out));
	}

	static void exportBlind(Path dir, int count) throws IOException {
		Random r = new Random(3003);
		List<Object> out = GoldenJson.arr();
		for (int i = 0; i < count; i++) {
			double x, z;
			double p = r.nextDouble();
			if (p < 0.7) {
				Ring ring = Ring.get(r.nextInt(5));
				double rad = (ring.innerRadius - 10 + r.nextDouble() * (ring.outerRadius - ring.innerRadius + 20)) * 2;
				double phi = r.nextDouble() * 2 * Math.PI;
				x = round2(rad * StrictMath.cos(phi));
				z = round2(rad * StrictMath.sin(phi));
			} else if (p < 0.9) {
				x = round2((r.nextDouble() - 0.5) * 4000);
				z = round2((r.nextDouble() - 0.5) * 4000);
			} else {
				x = round2((r.nextDouble() - 0.5) * 100);
				z = round2((r.nextDouble() - 0.5) * 100);
			}
			Integer fossil = r.nextDouble() < 0.3 ? r.nextInt(16) : null;
			boolean adv = true;
			McVersion v = i % 2 == 0 ? McVersion.PRE_119 : McVersion.POST_119;
			DivineContext div = divine(fossil);
			Calculator calc = new Calculator(new CalculatorSettings(adv, v), new ninjabrainbot.model.environmentstate.StandardDeviationSettings(0.1, 0.1, 0.03, 0.001));
			BlindResult br = calc.blind(new BlindPosition(x, z), div);
			out.add(GoldenJson.obj().put("id", "blind_" + i).put("nether_x", x).put("nether_z", z).put("fossil_x", fossil).put("mc_version", v.name()).put("result", blindJson(br)));
		}
		GoldenJson.write(dir.resolve("blind.json"), GoldenJson.obj().put("seed", 3003).put("scenarios", out));
	}

	static void exportAllAdvancements(Path dir, int count) throws IOException {
		Random r = new Random(3004);
		List<Object> out = GoldenJson.arr();
		double[] ys = { -50, 10, 25, 30, 30.5, 31, 45, 62.5, 62.9999, 63, 70, 80, 100.25, 160, 161, 165, 200 };
		for (int i = 0; i < count; i++) {
			Session s = new Session();
			boolean plus120 = r.nextBoolean();
			s.setting("all_advancements", true);
			s.setting("one_dot_twenty_plus_aa", plus120);
			s.setting("aa_toggle_type", "Automatic");
			int[] target = randomStrongholdChunk(r);
			double[] pos = positionNear(r, target[0] * 16 + 8, target[1] * 16 + 8, 100, 1500);
			boolean strongholdFirst = r.nextDouble() < 0.7;
			if (strongholdFirst) {
				for (int k = 0; k < 2; k++) {
					if (k > 0)
						pos = CalculatorFixtures.nextPosition(r, pos);
					s.op("clipboard", throwString(r, pos, noisyYaw(r, pos[0], pos[1], target, 0.03, 0)), true);
				}
			}
			s.op("enter_end", null, true);
			int n = 1 + r.nextInt(4);
			for (int k = 0; k < n; k++) {
				double q = r.nextDouble();
				String dim = q < 0.6 ? "overworld" : q < 0.7 ? "the_nether" : "the_end";
				double x = r.nextDouble() < 0.3 ? round2((r.nextDouble() - 0.5) * 600) : round2((r.nextDouble() - 0.5) * 6000);
				double z = r.nextDouble() < 0.3 ? round2((r.nextDouble() - 0.5) * 600) : round2((r.nextDouble() - 0.5) * 6000);
				double y = ys[r.nextInt(ys.length)];
				if (r.nextDouble() < 0.5)
					s.op("clipboard", f3c(dim, x, y, z, round2(r.nextDouble() * 720 - 360), round2(r.nextDouble() * 178 - 89)), true);
				else
					s.op("clipboard", String.format(Locale.ROOT, "/setblock %d %d %d minecraft:chest", r.nextInt(2000) - 1000, 64, r.nextInt(2000) - 1000), true);
			}
			if (r.nextDouble() < 0.2)
				s.op("reset_button", null, true);
			out.add(s.finish("aa_" + i));
		}
		GoldenJson.write(dir.resolve("all_advancements.json"), GoldenJson.obj().put("seed", 3004).put("scenarios", out));
	}

}
