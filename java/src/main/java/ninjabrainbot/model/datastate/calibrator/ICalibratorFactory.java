package ninjabrainbot.model.datastate.calibrator;

import ninjabrainbot.io.GameKey;
import ninjabrainbot.model.calibration.CalibrationMethod;
import ninjabrainbot.model.calibration.CalibrationWizard;

public interface ICalibratorFactory {

	/**
	 * For versions before 1.13, where the player copies the coordinates by hand.
	 */
	Calibrator createManualCalibrator(boolean isBoatCalibrator);

	Calibrator createGuidedCalibrator(CalibrationMethod method);

	/**
	 * The key that is pressed to type commands into Minecraft, K if the game's own is not known.
	 */
	GameKey getOpenCommandKey();

	CalibrationWizard createCalibrationWizard();

}
