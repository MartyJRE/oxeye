package ninjabrainbot.model.calibration;

import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.stream.Collectors;
import java.util.stream.IntStream;
import java.util.stream.StreamSupport;

import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.UnsavedPreferences;
import ninjabrainbot.io.preferences.enums.McVersion;
import org.json.JSONArray;
import org.json.JSONObject;
import org.json.JSONTokener;
import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

public class CalibrationAnalysisTests {

	/** From oxeye, see crates/oxeye-core/tests/export_calibration_for_java.rs. */
	private static final JSONObject EXPECTED = new JSONObject(new JSONTokener(CalibrationAnalysisTests.class.getResourceAsStream("/calibration.json")));

	@Test
	void resultsAreTheSameAsInOxeye() {
		JSONArray cases = EXPECTED.getJSONArray("analyses");
		assertTrue(cases.length() >= 100);
		for (int i = 0; i < cases.length(); i++) {
			JSONObject expectedCase = cases.getJSONObject(i);
			double[] errors = expectedCase.getJSONArray("errors").toList().stream().mapToDouble(error -> ((Number) error).doubleValue()).toArray();
			List<Boolean> choices = StreamSupport.stream(expectedCase.getJSONArray("choices").spliterator(), false)
					.map(choice -> choice instanceof Boolean ? (Boolean) choice : null).collect(Collectors.toList());
			checkAnalysis("Case " + i, expectedCase.getJSONObject("result"), new CalibrationAnalysis(errors, choices, expectedCase.getBoolean("corrected")));
		}
	}

	private static void checkAnalysis(String name, JSONObject expected, CalibrationAnalysis analysis) {
		assertEquals(expected.getJSONArray("statuses").toList(), analysis.statuses.stream().map(Enum::name).collect(Collectors.toList()), name);
		assertEquals(expected.getInt("required"), analysis.requiredThrows, name);
		assertEquals(expected.getBoolean("disagree"), analysis.doEstimatesDisagree, name);
		assertEquals(expected.getBoolean("bias_significant"), analysis.isBiasSignificant, name);
		if (expected.isNull("estimate")) {
			assertNull(analysis.estimate, name);
		} else {
			JSONArray estimate = expected.getJSONArray("estimate");
			assertEqualsRelatively(estimate.getDouble(0), analysis.estimate.sigma, 1e-12, name);
			assertEqualsRelatively(estimate.getDouble(1), analysis.estimate.lower, 1e-7, name);
			assertEqualsRelatively(estimate.getDouble(2), analysis.estimate.upper, 1e-7, name);
		}
		if (expected.isNull("robust"))
			assertNull(analysis.robustSigma, name);
		else
			assertEqualsRelatively(expected.getDouble("robust"), analysis.robustSigma, 1e-12, name);
		if (expected.isNull("bias")) {
			assertNull(analysis.bias, name);
		} else {
			assertEquals(expected.getJSONArray("bias").getDouble(0), analysis.bias.mean, 1e-12, name);
			assertEquals(expected.getJSONArray("bias").getDouble(1), analysis.bias.pValue, 1e-8, name);
		}
	}

	private static void assertEqualsRelatively(double expected, double actual, double tolerance, String name) {
		assertEquals(expected, actual, tolerance * Math.abs(expected), name);
	}

	@Test
	void examplesAreTheSameAsInOxeye() {
		NinjabrainBotPreferences preferences = new NinjabrainBotPreferences(new UnsavedPreferences());
		for (Object o : EXPECTED.getJSONArray("examples")) {
			JSONArray example = (JSONArray) o;
			preferences.mcVersion.set(McVersion.valueOf(example.getString(1)));
			double certainty = CalibrationExample.getCertainty(CalibrationMethod.fromId(example.getString(0)), example.getDouble(2), preferences);
			assertEquals(example.getDouble(3), certainty, 1e-6, example.toString());
		}
	}

	@Test
	void savingNeedsEnoughThrows() {
		int required = new CalibrationAnalysis(new double[0], Collections.emptyList(), false).requiredThrows;
		double[] errors = IntStream.range(0, required).mapToDouble(i -> i % 2 == 0 ? 0.01 : -0.01).toArray();
		assertEquals(0, new CalibrationAnalysis(errors, Collections.emptyList(), false).numberOfThrowsNeeded());
		assertEquals(3, new CalibrationAnalysis(Arrays.copyOf(errors, required - 3), Collections.emptyList(), false).numberOfThrowsNeeded());
	}

	@Test
	void correctingTheBiasLeavesTheSpreadAroundTheMean() {
		double[] errors = IntStream.range(0, 30).mapToDouble(i -> 0.05 + (i % 2 == 0 ? 0.01 : -0.01)).toArray();
		CalibrationAnalysis uncorrected = new CalibrationAnalysis(errors, Collections.emptyList(), false);
		assertTrue(uncorrected.isBiasSignificant);
		assertTrue(uncorrected.estimate.sigma > 0.05);
		assertEquals(-0.04, uncorrected.getCorrectedCrosshair(0.01), 1e-12);
		assertEquals(-1, uncorrected.getCorrectedCrosshair(-0.99));
		assertTrue(new CalibrationAnalysis(errors, Collections.emptyList(), true).estimate.sigma < 0.012);
	}

	@Test
	void targetFollowsTheMethod() {
		NinjabrainBotPreferences preferences = new NinjabrainBotPreferences(new UnsavedPreferences());
		assertEquals(SigmaTarget.SIGMA_BOAT, SigmaTarget.of(CalibrationMethod.BOAT, true, preferences));
		assertEquals(SigmaTarget.SIGMA, SigmaTarget.of(CalibrationMethod.NORMAL, false, preferences));
		assertEquals(SigmaTarget.SIGMA_ALT, SigmaTarget.of(CalibrationMethod.ZOOMED, true, preferences));
		assertEquals(SigmaTarget.SIGMA_ZOOMED, SigmaTarget.of(CalibrationMethod.ZOOMED, false, preferences));
		preferences.sigmaByView.set(false);
		assertEquals(SigmaTarget.SIGMA, SigmaTarget.of(CalibrationMethod.ZOOMED, false, preferences));
		for (SigmaTarget target : SigmaTarget.values()) {
			assertEquals(target, SigmaTarget.fromId(target.id));
			target.preference(preferences).set(0.0123f);
		}
		assertEquals(0.0123f, preferences.sigmaZoomed.get());
		assertFalse(CalibrationMethod.ZOOMED.isUsual(0.1));
	}

}
