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

	/**
	 * Adjustments by half a step, in halves, on top of the correction increments.
	 */
	default int correctionHalfSteps() {
		return 0;
	}

	default IEnderEyeThrow withHalfStepCorrection(double correction, int correctionIncrements, int correctionHalfSteps) {
		return withCorrection(correction, correctionIncrements);
	}

	/**
	 * Whether the throw was measured zoomed in, decided when it was added.
	 */
	default boolean isZoomed() {
		return false;
	}

	/**
	 * Height of the game window in pixels when the throw was measured, null if unknown.
	 */
	default Double gameHeight() {
		return null;
	}

	/**
	 * Vertical FOV in degrees when the throw was measured, null if unknown.
	 */
	default Double gameFov() {
		return null;
	}

	default IPlayerPosition getPlayerPosition() {
		return new LimitedPlayerPosition(xInOverworld(), zInOverworld(), horizontalAngle(), correctionIncrements());
	}

}
