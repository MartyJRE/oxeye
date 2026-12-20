package ninjabrainbot.model.statistics;

import ninjabrainbot.event.ObservableField;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.calculator.Calculator;
import ninjabrainbot.model.datastate.calculator.ICalculatorResult;
import ninjabrainbot.model.datastate.common.DetachedDomainModel;
import ninjabrainbot.model.datastate.divine.DivineContext;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.statistics.Posterior;
import ninjabrainbot.model.datastate.stronghold.Chunk;
import ninjabrainbot.model.datastate.stronghold.Ring;
import ninjabrainbot.model.domainmodel.IListComponent;
import ninjabrainbot.model.domainmodel.ListComponent;
import ninjabrainbot.model.environmentstate.CalculatorSettings;
import ninjabrainbot.model.environmentstate.StandardDeviationSettings;
import ninjabrainbot.util.TestEnderEyeThrow;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;
import org.junit.jupiter.params.provider.ValueSource;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

class PosteriorTests {

	@ParameterizedTest
	@ValueSource(booleans = { true, false })
	void contradictingThrows_giveFailedResultWithoutNaN(boolean useAdvancedStatistics) {
		double std = 0.01;
		Calculator calculator = new Calculator(new CalculatorSettings(useAdvancedStatistics, McVersion.PRE_119), new StandardDeviationSettings(std, std, std, std));
		DivineContext divineContext = new DivineContext(new DetachedDomainModel());
		IListComponent<IEnderEyeThrow> eyeThrows = new ListComponent<>("throw_list", new DetachedDomainModel(), 10);
		eyeThrows.add(new TestEnderEyeThrow(0, 0, 0, std));
		eyeThrows.add(new TestEnderEyeThrow(500, 0, 180, std));

		Posterior posterior = calculator.getPosterior(eyeThrows, divineContext);
		assertFalse(posterior.getChunks().isEmpty());
		for (Chunk chunk : posterior.getChunks())
			assertTrue(Double.isFinite(chunk.weight), "Weight of " + chunk + " is not finite");

		ICalculatorResult result = calculator.triangulate(eyeThrows, new ObservableField<>(eyeThrows.get(1).getPlayerPosition()), divineContext);
		assertFalse(result.success());
	}

	@ParameterizedTest
	@CsvSource({ "7000.5, 7000.5, 0.1", "12000.5, -12000.5, 0.01", "100000, 100000, 0.001" })
	void throwFromDiagonalTowardsOrigin_givesFiniteNormalizedWeights(double x, double z, double std) {
		Calculator calculator = new Calculator(new CalculatorSettings(true, McVersion.PRE_119), new StandardDeviationSettings(std, std, std, std));
		DivineContext divineContext = new DivineContext(new DetachedDomainModel());
		IListComponent<IEnderEyeThrow> eyeThrows = new ListComponent<>("throw_list", new DetachedDomainModel(), 10);
		eyeThrows.add(new TestEnderEyeThrow(x, z, -180.0 / Math.PI * Math.atan2(-x, -z), std));

		Posterior posterior = calculator.getPosterior(eyeThrows, divineContext);
		assertFalse(posterior.getChunks().isEmpty());
		double weightSum = 0;
		for (Chunk chunk : posterior.getChunks()) {
			assertTrue(Double.isFinite(chunk.weight), "Weight of " + chunk + " is not finite");
			weightSum += chunk.weight;
		}
		assertEquals(1.0, weightSum, 1e-9);
	}

	@ParameterizedTest
	@CsvSource({ "0, 0, -90, 0.1", "2000, 0, -90, 0.03", "-2000, 2000, 135, 0.1", "3000, 0, 90, 0.03" })
	void closestStrongholdCondition_givesZeroWeightOutsideEveryRing(double x, double z, double angle, double std) {
		Calculator calculator = new Calculator(new CalculatorSettings(true, McVersion.PRE_119), new StandardDeviationSettings(std, std, std, std));
		DivineContext divineContext = new DivineContext(new DetachedDomainModel());
		IListComponent<IEnderEyeThrow> eyeThrows = new ListComponent<>("throw_list", new DetachedDomainModel(), 10);
		eyeThrows.add(new TestEnderEyeThrow(x, z, angle, std));

		Posterior posterior = calculator.getPosterior(eyeThrows, divineContext);
		int chunksOutsideRings = 0;
		for (Chunk chunk : posterior.getChunks()) {
			if (Ring.get(Math.sqrt(chunk.x * chunk.x + chunk.z * chunk.z)) == null) {
				assertEquals(0, chunk.weight, "Weight of " + chunk + " should be 0");
				chunksOutsideRings++;
			}
		}
		assertTrue(chunksOutsideRings > 0);
	}

}
