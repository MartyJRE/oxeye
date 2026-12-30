package ninjabrainbot.model.datastate.endereye;

import ninjabrainbot.model.datastate.common.IDetailedPlayerPosition;
import ninjabrainbot.model.environmentstate.StandardDeviationSettings;

/**
 * Represents an eye of ender throw, from a normal F3+C command.
 */
public class NormalEnderEyeThrow extends EnderEyeThrow {

	private boolean altStandardDeviation;

	public NormalEnderEyeThrow(IDetailedPlayerPosition detailedPlayerPosition, double crosshairCorrection) {
		this(detailedPlayerPosition.xInOverworld(), detailedPlayerPosition.zInOverworld(), getCorrectedHorizontalAngle(detailedPlayerPosition.horizontalAngle(), crosshairCorrection),
				detailedPlayerPosition.verticalAngle(), 0, 0, false);
	}

	private NormalEnderEyeThrow(double x, double z, double horizontalAngle, double verticalAngle, double correction, int correctionIncrements, boolean altStandardDeviation) {
		super(x, z, horizontalAngle, verticalAngle, correction, correctionIncrements);
		this.altStandardDeviation = altStandardDeviation;
	}

	@Override
	public IEnderEyeThrow withToggledAltStd() {
		NormalEnderEyeThrow copy = (NormalEnderEyeThrow) copy();
		copy.altStandardDeviation = !altStandardDeviation;
		return copy;
	}

	@Override
	public double getStandardDeviation(StandardDeviationSettings standardDeviationSettings) {
		if (altStandardDeviation)
			return standardDeviationSettings.altStd;
		return isZoomed() && standardDeviationSettings.zoomedStd != null ? standardDeviationSettings.zoomedStd : standardDeviationSettings.std;
	}

	@Override
	public double getExpectedStandardDeviationForNextEnderEyeThrow(StandardDeviationSettings standardDeviationSettings) {
		return standardDeviationSettings.std;
	}

	@Override
	public EnderEyeThrowType getType() {
		return altStandardDeviation ? EnderEyeThrowType.NORMAL_WITH_ALT_STD : EnderEyeThrowType.NORMAL;
	}

}
