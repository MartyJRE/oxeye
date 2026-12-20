package ninjabrainbot.model.calculator;

import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.blind.BlindPosition;
import ninjabrainbot.model.datastate.calculator.Calculator;
import ninjabrainbot.model.datastate.common.DetachedDomainModel;
import ninjabrainbot.model.datastate.divine.DivineContext;
import ninjabrainbot.model.environmentstate.CalculatorSettings;
import ninjabrainbot.model.environmentstate.StandardDeviationSettings;
import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;

public class BlindHighrollTests {

	// Expected values are Monte Carlo estimates (5e7 worlds) of the chance that a stronghold is within 400 blocks
	// of the blind position, using the vanilla ring generation and measuring to 16 * chunk + getStrongholdChunkCoord.
	@ParameterizedTest
	@CsvSource({
			"PRE_119, 0, -120, 0.00113",
			"POST_119, 0, -120, 0.00074",
			"PRE_119, -90, -90, 0.00437",
			"POST_119, -90, -90, 0.00331",
			"PRE_119, 21.65, 170.19, 0.05532",
			"POST_119, 21.65, 170.19, 0.05668",
			"PRE_119, 140, 40, 0.01902",
			"POST_119, 140, 40, 0.01992",
	})
	public void highrollProbabilityMatchesStrongholdGeneration(McVersion version, double netherX, double netherZ, double expectedProbability) {
		Calculator calculator = new Calculator(new CalculatorSettings(true, version), new StandardDeviationSettings(0.01, 0.01, 0.01, 0.01));

		double probability = calculator.blind(new BlindPosition(netherX, netherZ), new DivineContext(new DetachedDomainModel())).highrollProbability;

		Assertions.assertEquals(expectedProbability, probability, expectedProbability * 0.03);
	}

}
