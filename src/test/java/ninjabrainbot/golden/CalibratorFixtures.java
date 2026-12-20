package ninjabrainbot.golden;

import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import ninjabrainbot.golden.GoldenCommon.Config;
import ninjabrainbot.golden.GoldenJson.Obj;
import ninjabrainbot.io.KeyPresser;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.calibrator.Calibrator;
import ninjabrainbot.model.datastate.common.DetailedPlayerPosition;
import ninjabrainbot.model.datastate.common.LimitedPlayerPosition;
import ninjabrainbot.model.datastate.endereye.MCDimension;
import ninjabrainbot.model.environmentstate.CalculatorSettings;
import ninjabrainbot.util.FakeCoordinateInputSource;
import org.mockito.MockedConstruction;
import org.mockito.Mockito;

import static ninjabrainbot.golden.GoldenCommon.*;

/**
 * Drives the Calibrator with a mocked KeyPresser (no real key presses) and records the commands it would issue.
 * The suggested alpha of each next throw contains uniform noise from an unseeded Random, so only x, z and
 * "alpha within 5 degrees of the bearing to the best prediction" are deterministic.
 */
public class CalibratorFixtures {

	static final Pattern TP = Pattern.compile("^tp @p (\\S+) (\\S+) (\\S+) (\\S+) (\\S+)$");

	public static void export(Path dir, double scale) throws IOException {
		System.setProperty("net.bytebuddy.experimental", "true");
		List<Object> out = GoldenJson.arr();
		boolean[][] modes = { { false, false }, { false, false }, { false, true }, { true, false }, { true, true }, { false, false }, { false, false } };
		for (int i = 0; i < (int) Math.max(1, modes.length * scale); i++) {
			out.add(session(i, modes[i % modes.length][0], modes[i % modes.length][1]));
		}
		GoldenJson.write(dir.resolve("calibrator.json"), GoldenJson.obj().put("seed", 6001).put("scenarios", out));
	}

	static Obj session(int index, boolean boat, boolean manual) {
		Random r = new Random(6001 + index);
		Config c = new Config();
		c.version = index % 2 == 0 ? McVersion.PRE_119 : McVersion.POST_119;
		c.adv = index != 3;
		c.sensitivityAutomatic = 0.012727597f;
		c.sensitivityManual = 0.4341732f;
		c.crosshair = index == 4 ? 0.0123 : 0;
		apply(c);
		ninjabrainbot.model.datastate.stronghold.Ring ring0 = ninjabrainbot.model.datastate.stronghold.Ring.get(0);
		double rad0 = ring0.innerRadius + r.nextDouble() * (ring0.outerRadius - ring0.innerRadius), phi0 = r.nextDouble() * 2 * Math.PI;
		int[] target = { (int) Math.round(rad0 * StrictMath.cos(phi0)), (int) Math.round(rad0 * StrictMath.sin(phi0)) };
		double trueSigma = 0.03;
		int strongholdOffset = ninjabrainbot.model.datastate.stronghold.StrongholdConstants.getStrongholdChunkCoord(c.version);
		boolean movedCase = index == 5;
		boolean hotkeyCase = index == 6;

		List<String> commands = new ArrayList<>();
		FakeCoordinateInputSource source = new FakeCoordinateInputSource();
		List<Object> steps = GoldenJson.arr();
		Obj o = GoldenJson.obj().put("id", "calibrator_" + index).put("boat", boat).put("manual", manual).put("mc_version", c.version.name())
				.put("adv_statistics", c.adv).put("crosshair_correction", c.crosshair).put("true_stronghold_chunk", GoldenJson.arr(target[0], target[1]))
				.put("true_sigma", trueSigma).put("sensitivity_automatic", prefs.sensitivityAutomatic.get()).put("sensitivity_manual_f32", prefs.sensitivityManual.get());
		try (MockedConstruction<KeyPresser> mocked = Mockito.mockConstruction(KeyPresser.class, (mock, ctx) -> {
			Mockito.doAnswer(inv -> {
				commands.add(inv.getArgument(0));
				return null;
			}).when(mock).paste(Mockito.anyString());
		})) {
			Calibrator cal = new Calibrator(new CalculatorSettings(c.adv, c.version), source, prefs, boat, manual);
			double x = 0.5, z = 0.5;
			int seen = 0;
			for (int k = 0; k < 12; k++) {
				double measuredYaw;
				double ix = x, iz = z;
				if (movedCase && k == 3) {
					ix += 1.0;
				}
				double exact = yawTo(ix, iz, target[0] * 16 + strongholdOffset, target[1] * 16 + strongholdOffset) + r.nextGaussian() * trueSigma;
				if (k == 0)
					exact = round2(r.nextDouble() * 360 - 180);
				if (boat) {
					double sens = manual ? prefs.sensitivityManual.get() : prefs.sensitivityAutomatic.get();
					double pre = sens * (double) 0.6f + (double) 0.2f;
					pre = pre * pre * pre * 8.0D;
					double minInc = pre * 0.15D;
					exact = (float) (Math.round(exact / minInc) * minInc);
				}
				measuredYaw = round2(exact);
				int incs = 0;
				Obj in = GoldenJson.obj().put("x", ix).put("z", iz).put("yaw", measuredYaw);
				if (manual) {
					ix = Math.floor(ix) + 0.5;
					iz = Math.floor(iz) + 0.5;
					if (movedCase && k == 3)
						ix = Math.floor(x) + 1.5;
					incs = r.nextInt(3) - 1;
					in.put("x", ix).put("z", iz).put("correction_increments", incs);
					source.whenNewLimitedPlayerPositionInputted.notifySubscribers(new LimitedPlayerPosition(ix, iz, measuredYaw, incs));
				} else {
					in.put("y", 251.0).put("pitch", -31.2);
					source.whenNewDetailedPlayerPositionInputted.notifySubscribers(new DetailedPlayerPosition(ix, 251.0, iz, measuredYaw, -31.2, MCDimension.OVERWORLD));
				}
				if (hotkeyCase && k >= 2 && k % 2 == 0) {
					prefs.hotkeyIncrement.execute();
					in.put("hotkey", "increment");
				}
				Obj nextTp = null;
				for (String cmd : commands) {
					Matcher m = TP.matcher(cmd);
					if (m.matches() && m.group(2).equals("251"))
						nextTp = GoldenJson.obj().put("x", Double.parseDouble(m.group(1))).put("z", Double.parseDouble(m.group(3))).put("pitch", Double.parseDouble(m.group(5)));
				}
				Obj step = GoldenJson.obj().put("input", in);
				List<Object> cmds = GoldenJson.arr();
				for (String command : commands)
					cmds.add(command.replaceAll("^(tp @p \\S+ \\S+ \\S+ )\\S+( \\S+)$", "$1ALPHA$2"));
				step.put("commands", cmds);
				commands.clear();
				step.put("num_throws", cal.getNumThrows()).put("ready_to_calibrate", cal.isReadyToCalibrate()).put("stronghold_determined", cal.isStrongholdDetermined());
				step.put("std", cal.getSTD(c.version)).put("errors", cal.getErrors(c.version));
				ninjabrainbot.model.datastate.calculator.ICalculatorResult res = new ninjabrainbot.model.datastate.calculator.Calculator(new CalculatorSettings(c.adv, c.version),
						new ninjabrainbot.model.environmentstate.StandardDeviationSettings(0.2, 0.2, 0.2, 0.2)).triangulate(cal.getThrows(), new ninjabrainbot.event.ObservableField<>(null), divine(null));
				step.put("best_chunk", res == null ? null : GoldenJson.arr(res.getBestPrediction().chunk.x, res.getBestPrediction().chunk.z, res.getBestPrediction().chunk.weight));
				step.put("next_tp", nextTp);
				if (nextTp != null) {
					x = (Double) nextTp.get("x");
					z = (Double) nextTp.get("z");
				}
				steps.add(step);
				if (cal.isStrongholdDetermined() && k >= 8)
					break;
			}
			List<Object> throwsJson = GoldenJson.arr();
			cal.getThrows().forEach(t -> throwsJson.add(throwJson(t, new ninjabrainbot.model.environmentstate.StandardDeviationSettings(0.2, 0.2, 0.2, 0.2))));
			o.put("final_throws", throwsJson);
			cal.dispose();
		}
		o.put("steps", steps);
		return o;
	}

}
