package ninjabrainbot.model.datastate.calibrator;

import java.awt.AWTException;
import java.util.function.BooleanSupplier;

import ninjabrainbot.io.GameKey;
import ninjabrainbot.io.gameview.IGameViewProvider;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.model.calibration.CalibrationHistory;
import ninjabrainbot.model.calibration.CalibrationMethod;
import ninjabrainbot.model.calibration.CalibrationWizard;
import ninjabrainbot.model.datastate.common.IPlayerPositionInputSource;
import ninjabrainbot.model.environmentstate.CalculatorSettings;

public class CalibratorFactory implements ICalibratorFactory {

	private final IPlayerPositionInputSource playerPositionInputSource;
	private final NinjabrainBotPreferences preferences;
	private final IGameViewProvider gameViewProvider;
	private final BooleanSupplier isBoatAngleKnown;
	private final CalibrationHistory calibrationHistory;

	public CalibratorFactory(IPlayerPositionInputSource playerPositionInputSource, NinjabrainBotPreferences preferences, IGameViewProvider gameViewProvider, BooleanSupplier isBoatAngleKnown, CalibrationHistory calibrationHistory) {
		this.playerPositionInputSource = playerPositionInputSource;
		this.preferences = preferences;
		this.gameViewProvider = gameViewProvider;
		this.isBoatAngleKnown = isBoatAngleKnown;
		this.calibrationHistory = calibrationHistory;
	}

	@Override
	public Calibrator createManualCalibrator(boolean isBoatCalibrator) {
		return new Calibrator(createCalculatorSettings(), playerPositionInputSource, preferences, isBoatCalibrator, true, createCommandTyper(GameKey.K), gameViewProvider, null);
	}

	@Override
	public Calibrator createGuidedCalibrator(CalibrationMethod method) {
		ThrowValidation validation = new ThrowValidation(method.maxPlausibleError, method == CalibrationMethod.NORMAL);
		return new Calibrator(createCalculatorSettings(), playerPositionInputSource, preferences, method == CalibrationMethod.BOAT, false, createCommandTyper(getOpenCommandKey()), gameViewProvider, validation);
	}

	@Override
	public GameKey getOpenCommandKey() {
		String openCommandKey = gameViewProvider.current().openCommandKey;
		GameKey gameKey = openCommandKey == null ? null : GameKey.fromMinecraft(openCommandKey);
		return gameKey == null ? GameKey.K : gameKey;
	}

	@Override
	public CalibrationWizard createCalibrationWizard() {
		return new CalibrationWizard(preferences, gameViewProvider, isBoatAngleKnown, this, calibrationHistory);
	}

	/**
	 * The calibrator waits until the calculator is certain, which the robust model never entirely is.
	 */
	private CalculatorSettings createCalculatorSettings() {
		return new CalculatorSettings(preferences.useAdvStatistics.get(), preferences.mcVersion.get());
	}

	protected ICommandTyper createCommandTyper(GameKey openCommandKey) {
		try {
			return new RobotCommandTyper(openCommandKey);
		} catch (AWTException e) {
			throw new RuntimeException(e);
		}
	}

}
