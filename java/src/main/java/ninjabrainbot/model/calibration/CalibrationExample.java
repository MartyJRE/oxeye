package ninjabrainbot.model.calibration;

import ninjabrainbot.event.ArrayListImplementingReadOnlyList;
import ninjabrainbot.event.ObservableField;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.calculator.Calculator;
import ninjabrainbot.model.datastate.calculator.ICalculatorResult;
import ninjabrainbot.model.datastate.common.DetachedDomainModel;
import ninjabrainbot.model.datastate.common.DetailedPlayerPosition;
import ninjabrainbot.model.datastate.divine.DivineContext;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.MCDimension;
import ninjabrainbot.model.datastate.endereye.NormalEnderEyeThrow;
import ninjabrainbot.model.datastate.stronghold.StrongholdConstants;
import ninjabrainbot.model.environmentstate.CalculatorSettings;
import ninjabrainbot.model.environmentstate.StandardDeviationSettings;

/**
 * Shows what a standard deviation means, with two perfectly measured throws about 1300 blocks from a stronghold.
 */
class CalibrationExample {

	static double getCertainty(CalibrationMethod method, double sigma, NinjabrainBotPreferences preferences) {
		McVersion version = preferences.mcVersion.get();
		double targetX = 75 * 16 + StrongholdConstants.getStrongholdChunkCoord(version);
		double targetZ = 30 * 16 + StrongholdConstants.getStrongholdChunkCoord(version);
		ArrayListImplementingReadOnlyList<IEnderEyeThrow> eyeThrows = new ArrayListImplementingReadOnlyList<>();
		eyeThrows.add(createThrow(0, 0, targetX, targetZ));
		eyeThrows.add(createThrow(-method.exampleDistance / 3.0, method.exampleDistance * 0.943, targetX, targetZ));

		Calculator calculator = new Calculator(new CalculatorSettings(preferences.useAdvStatistics.get(), version), new StandardDeviationSettings(sigma, sigma, sigma, sigma));
		ICalculatorResult result = calculator.triangulate(eyeThrows, new ObservableField<>(null), new DivineContext(new DetachedDomainModel()));
		return result.getBestPrediction().chunk.weight;
	}

	private static IEnderEyeThrow createThrow(double x, double z, double targetX, double targetZ) {
		double angle = -Math.toDegrees(Math.atan2(targetX - x, targetZ - z));
		// Reverses the correction for the packets of a real throw
		double measuredAngle = angle + 0.000824 * Math.sin((angle + 45) * Math.PI / 180.0);
		return new NormalEnderEyeThrow(new DetailedPlayerPosition(x, 80, z, measuredAngle, -31.2, MCDimension.OVERWORLD), 0);
	}

}
