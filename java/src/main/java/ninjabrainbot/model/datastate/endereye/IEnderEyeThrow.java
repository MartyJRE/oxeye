package ninjabrainbot.model.datastate.endereye;

import java.io.Serializable;

import ninjabrainbot.model.datastate.common.IOverworldRay;
import ninjabrainbot.model.datastate.common.IPlayerPosition;
import ninjabrainbot.model.datastate.common.LimitedPlayerPosition;
import ninjabrainbot.model.environmentstate.StandardDeviationSettings;

public interface IEnderEyeThrow extends IOverworldRay, Serializable {

	double verticalAngle();

	double horizontalAngleWithoutCorrection();

	double correction();

	int correctionIncrements();

	double getStandardDeviation(StandardDeviationSettings standardDeviationHandler);

	double getExpectedStandardDeviationForNextEnderEyeThrow(StandardDeviationSettings standardDeviationHandler);

	IEnderEyeThrow withCorrection(double correction, int correctionIncrements);

	IEnderEyeThrow withToggledAltStd();

	EnderEyeThrowType getType();

	default ThrowTrust trust() {
		return ThrowTrust.AUTO;
	}

	default boolean isIgnored() {
		return trust() == ThrowTrust.IGNORED;
	}

	default IEnderEyeThrow withTrust(ThrowTrust trust) {
		return this;
	}

	default IPlayerPosition getPlayerPosition() {
		return new LimitedPlayerPosition(xInOverworld(), zInOverworld(), horizontalAngle(), correctionIncrements());
	}

}
