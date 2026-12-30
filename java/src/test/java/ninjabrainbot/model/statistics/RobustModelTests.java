package ninjabrainbot.model.statistics;

import java.io.InputStream;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.stream.StreamSupport;

import ninjabrainbot.event.ArrayListImplementingReadOnlyList;
import ninjabrainbot.event.ObservableField;
import ninjabrainbot.integrationtests.IntegrationTestBuilder;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.io.preferences.enums.StrongholdModelType;
import ninjabrainbot.model.datastate.calculator.Calculator;
import ninjabrainbot.model.datastate.calculator.ICalculatorResult;
import ninjabrainbot.model.datastate.common.ResultType;
import ninjabrainbot.model.datastate.divine.DivineContext;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.ThrowTrust;
import ninjabrainbot.model.datastate.statistics.MismeasureProbability;
import ninjabrainbot.model.datastate.stronghold.Chunk;
import ninjabrainbot.model.domainmodel.DomainModel;
import ninjabrainbot.model.environmentstate.CalculatorSettings;
import ninjabrainbot.model.environmentstate.StandardDeviationSettings;
import ninjabrainbot.model.information.InformationMessageList;
import ninjabrainbot.util.TestEnderEyeThrow;
import org.json.JSONArray;
import org.json.JSONObject;
import org.json.JSONTokener;
import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

public class RobustModelTests {

	private static final String[] THROWS_AT_SEED = {
			"/execute in minecraft:overworld run tp @s -106.70 70.00 -186.21 138.83 -31.50",
			"/execute in minecraft:overworld run tp @s -63.05 70.00 -173.85 138.08 -31.50",
			"/execute in minecraft:overworld run tp @s -9.01 70.00 -191.00 136.56 -31.50",
	};

	/**
	 * The expected results are from oxeye, see crates/oxeye-core/tests/export_robust_for_java.rs.
	 */
	@Test
	void resultsAreTheSameAsInOxeye() {
		InputStream stream = RobustModelTests.class.getResourceAsStream("/robust_model.json");
		JSONArray cases = new JSONArray(new JSONTokener(stream));
		assertTrue(cases.length() >= 100);
		for (int i = 0; i < cases.length(); i++)
			checkCase("Case " + i, cases.getJSONObject(i));
	}

	private static void checkCase(String name, JSONObject expectedCase) {
		double sigma = expectedCase.getDouble("sigma");
		ArrayListImplementingReadOnlyList<IEnderEyeThrow> eyeThrows = new ArrayListImplementingReadOnlyList<>();
		for (Object o : expectedCase.getJSONArray("throws")) {
			JSONArray t = (JSONArray) o;
			eyeThrows.add(new TestEnderEyeThrow(t.getDouble(0), t.getDouble(1), t.getDouble(2), sigma, ThrowTrust.valueOf(t.getString(3))));
		}
		CalculatorSettings settings = new CalculatorSettings(expectedCase.getBoolean("advanced"), McVersion.valueOf(expectedCase.getString("version")), StrongholdModelType.ROBUST);
		ICalculatorResult result = new Calculator(settings, new StandardDeviationSettings(sigma, sigma, sigma, sigma))
				.triangulate(eyeThrows, new ObservableField<>(null), new DivineContext(new DomainModel()));

		if (expectedCase.isNull("result")) {
			assertNull(result, name);
			return;
		}
		JSONObject expected = expectedCase.getJSONObject("result");
		assertEquals(expected.getBoolean("success"), result.success(), name);
		for (Object o : expected.getJSONArray("chunks")) {
			JSONArray expectedChunk = (JSONArray) o;
			Chunk chunk = result.getTopChunks().stream().filter(c -> c.x == expectedChunk.getInt(0) && c.z == expectedChunk.getInt(1)).findFirst().orElseThrow(() -> new AssertionError(name + " misses " + expectedChunk));
			assertEquals(expectedChunk.getDouble(2), chunk.weight, 1e-9, name);
		}
		JSONArray expectedProbabilities = expected.getJSONArray("mismeasured");
		List<MismeasureProbability> probabilities = result.getMismeasureProbabilities();
		assertEquals(expectedProbabilities.length(), probabilities.size(), name);
		for (int i = 0; i < probabilities.size(); i++) {
			if (expectedProbabilities.isNull(i)) {
				assertNull(probabilities.get(i), name);
				continue;
			}
			assertEquals(expectedProbabilities.getJSONArray(i).getDouble(0), probabilities.get(i).overall, 1e-9, name);
			assertEquals(expectedProbabilities.getJSONArray(i).getDouble(1), probabilities.get(i).ifMostProbableChunk, 1e-9, name);
		}
		assertEquals(expected.getJSONArray("suspected").toList(), result.getSuspectedThrows(), name);
	}

	private static IntegrationTestBuilder createBuilder() {
		IntegrationTestBuilder builder = new IntegrationTestBuilder().withRobustModel();
		builder.preferences.sigma.set(0.03f);
		return builder;
	}

	private static void assertTopPredictionIsCorrect(IntegrationTestBuilder builder) {
		Chunk chunk = builder.dataState.calculatorResult().get().getBestPrediction().chunk;
		assertEquals(Arrays.asList(-84, -100), Arrays.asList(chunk.x, chunk.z));
	}

	private static boolean hasMessage(InformationMessageList messages, String type) {
		return StreamSupport.stream(messages.get().spliterator(), false).anyMatch(message -> message.type.equals(type));
	}

	@Test
	void movedThrowIsSetAsideOnARealSeed() {
		IntegrationTestBuilder builder = createBuilder();
		InformationMessageList messages = builder.createInformationMessageList();
		builder.setClipboard(THROWS_AT_SEED[0].replace("138.83", "140.83"));
		builder.setClipboard(THROWS_AT_SEED[1]);
		builder.setClipboard(THROWS_AT_SEED[2]);
		assertTopPredictionIsCorrect(builder);
		assertEquals(Collections.singletonList(0), builder.dataState.calculatorResult().get().getSuspectedThrows());
		assertTrue(hasMessage(messages, "SUSPECTED_THROW"));

		builder.preferences.strongholdModel.set(StrongholdModelType.CLASSIC);
		ICalculatorResult classic = builder.dataState.calculatorResult().get();
		assertFalse(classic.success() && classic.getBestPrediction().chunk.x == -84);
		assertFalse(hasMessage(messages, "SUSPECTED_THROW"));
	}

	@Test
	void ignoringAndTrustingThrows() {
		IntegrationTestBuilder builder = createBuilder();
		for (String clipboard : THROWS_AT_SEED)
			builder.setClipboard(clipboard);
		builder.setClipboard("/execute in minecraft:overworld run tp @s 20.00 70.00 -191.00 10.00 -31.50");
		builder.triggerHotkey(builder.preferences.hotkeyIgnoreLastThrow);
		assertTrue(builder.dataState.getThrowList().getLast().isIgnored());
		assertTopPredictionIsCorrect(builder);
		assertNull(builder.dataState.calculatorResult().get().getMismeasureProbabilities().get(3));

		builder.toggleThrowTrust(3, ThrowTrust.TRUSTED);
		assertEquals(0, builder.dataState.calculatorResult().get().getMismeasureProbabilities().get(3).overall);
		builder.toggleThrowTrust(3, ThrowTrust.TRUSTED);
		assertEquals(ThrowTrust.AUTO, builder.dataState.getThrowList().getLast().trust());

		builder.domainModel.undoUnderWriteLock();
		assertEquals(ThrowTrust.TRUSTED, builder.dataState.getThrowList().getLast().trust());
	}

	@Test
	void trustSurvivesAngleAdjustmentsAndIgnoringEverythingGivesNoResult() {
		IntegrationTestBuilder builder = createBuilder();
		builder.setClipboard(THROWS_AT_SEED[0]);
		builder.triggerHotkey(builder.preferences.hotkeyIgnoreLastThrow);
		builder.inputSubpixelCorrections(2);
		assertTrue(builder.dataState.getThrowList().getLast().isIgnored());
		assertEquals(0.02, builder.dataState.getThrowList().getLast().correction(), 1e-9);
		assertNull(builder.dataState.calculatorResult().get());
		assertEquals(ResultType.NONE, builder.dataState.resultType().get());
	}

}
