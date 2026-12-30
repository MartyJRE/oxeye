package ninjabrainbot.model.calibration;

import java.math.BigDecimal;
import java.math.RoundingMode;
import java.util.ArrayList;
import java.util.List;

import ninjabrainbot.io.GameKey;
import ninjabrainbot.io.gameview.GameView;
import ninjabrainbot.io.gameview.ViewClass;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.enums.AngleAdjustmentType;
import ninjabrainbot.model.calibration.CalibrationCheck.Level;

/**
 * Compares the settings with the game. Settings that do not match how the player measures make every throw wrong in the same way,
 * and no number of throws averages that out.
 */
public class CalibrationChecklist {

	private final NinjabrainBotPreferences preferences;
	private final GameView gameView;
	private final ViewClass viewClass;
	private final boolean isAdjustmentTall;

	public CalibrationChecklist(NinjabrainBotPreferences preferences, GameView gameView, Double displayHeight) {
		this.preferences = preferences;
		this.gameView = gameView;
		viewClass = ViewClass.of(gameView.height, displayHeight, preferences.resolutionHeight.get());
		isAdjustmentTall = preferences.angleAdjustmentType.get() == AngleAdjustmentType.TALL;
	}

	public CalibrationMethod getSuggestedMethod() {
		if (preferences.usePreciseAngle.get())
			return CalibrationMethod.BOAT;
		// EyeZoom does not change the window, but the adjustment type tells that the player zooms in
		return viewClass == ViewClass.TALL || isAdjustmentTall ? CalibrationMethod.ZOOMED : CalibrationMethod.NORMAL;
	}

	/**
	 * Why the suggested method is suggested.
	 */
	public CalibrationCheck getReasonForSuggestion(boolean isBoatAngleKnown) {
		if (preferences.usePreciseAngle.get())
			return ok(isBoatAngleKnown ? "calibrator.detected.boat_angle" : "calibrator.detected.boat_mode");
		if (viewClass == ViewClass.TALL)
			return ok("calibrator.detected.tall", format(gameView.height, 0));
		if (isAdjustmentTall)
			return ok("calibrator.detected.tall_adjustment");
		if (viewClass == ViewClass.NORMAL)
			return ok("calibrator.detected.normal", format(gameView.height, 0));
		return warning("calibrator.detected.nothing");
	}

	public List<CalibrationCheck> check(CalibrationMethod method) {
		List<CalibrationCheck> checks = new ArrayList<>();
		checks.add(checkDetection());
		checks.add(checkOpenCommandKey());
		if (method == CalibrationMethod.ZOOMED)
			checks.add(isAdjustmentTall ? ok("calibrator.check.adjustment_tall") : error("calibrator.check.adjustment_not_tall"));
		if (method == CalibrationMethod.NORMAL)
			checks.add(isAdjustmentTall ? warning("calibrator.check.adjustment_tall_in_normal") : ok("calibrator.check.adjustment_ok"));
		if (method == CalibrationMethod.NORMAL && viewClass == ViewClass.TALL)
			checks.add(error("calibrator.check.window_tall_in_normal", format(gameView.height, 0)));
		if (method == CalibrationMethod.ZOOMED || method == CalibrationMethod.BOAT && isAdjustmentTall && viewClass == ViewClass.NORMAL)
			checks.add(checkZoomHeight());
		if (method == CalibrationMethod.ZOOMED)
			checks.add(checkFov());
		if (method == CalibrationMethod.BOAT) {
			if (!preferences.usePreciseAngle.get())
				checks.add(warning("calibrator.check.boat_mode_off"));
			checks.add(checkSensitivity());
		}
		double correction = preferences.crosshairCorrection.get();
		checks.add(Math.abs(correction) > 0.1 ? warning("calibrator.check.crosshair_large", format(correction, 4)) : ok("calibrator.check.crosshair_ok", format(correction, 4)));
		return checks;
	}

	private CalibrationCheck checkDetection() {
		if (gameView.height == null && gameView.fov == null)
			return warning("calibrator.check.nothing_detected");
		return ok("calibrator.check.detected", format(gameView.height, 0), format(gameView.fov, 0), format(gameView.mouseSensitivity, 6));
	}

	private CalibrationCheck checkOpenCommandKey() {
		if (gameView.openCommandKey == null)
			return warning("calibrator.check.command_key_unknown");
		GameKey key = GameKey.fromMinecraft(gameView.openCommandKey);
		return key == null ? error("calibrator.check.command_key_unusable") : ok("calibrator.check.command_key", key.label);
	}

	private CalibrationCheck checkZoomHeight() {
		double setting = preferences.resolutionHeight.get();
		switch (viewClass) {
			case NORMAL:
				if (setting < ViewClass.DEFAULT_MIN_TALL_HEIGHT)
					return error("calibrator.check.height_setting_not_tall", format(setting, 0), format(gameView.height, 0));
				return ok("calibrator.check.window_not_tall", format(setting, 0), format(gameView.height, 0));
			case TALL:
				if (!preferences.autoDetectGameView.get() && Math.abs(gameView.height - setting) > 0.5)
					return error("calibrator.check.height_mismatch", format(gameView.height, 0), format(setting, 0));
				return ok("calibrator.check.height_ok", format(gameView.height, 0));
			default:
				return warning("calibrator.check.height_unknown");
		}
	}

	private CalibrationCheck checkFov() {
		double setting = preferences.gameFov.get();
		if (gameView.fov == null)
			return warning("calibrator.check.fov_unknown", format(setting, 0));
		boolean isSettingDifferent = Math.abs(gameView.fov - setting) > 0.01;
		if (isSettingDifferent && !preferences.autoDetectGameView.get())
			return error("calibrator.check.fov_mismatch", format(gameView.fov, 0), format(setting, 0));
		if (isSettingDifferent && Math.abs(gameView.fov - 30.0) > 0.01)
			return warning("calibrator.check.fov_not_30", format(gameView.fov, 0));
		return ok("calibrator.check.fov_ok", format(gameView.fov, 0));
	}

	private CalibrationCheck checkSensitivity() {
		double setting = preferences.sensitivityAutomatic.get();
		if (gameView.mouseSensitivity == null)
			return warning("calibrator.check.sensitivity_unknown", format(setting, 6));
		if (Math.abs(gameView.mouseSensitivity - setting) > 1e-6)
			return error("calibrator.check.sensitivity_mismatch", format(gameView.mouseSensitivity, 6), format(setting, 6));
		return ok("calibrator.check.sensitivity_ok", format(gameView.mouseSensitivity, 6));
	}

	private static String format(Double value, int maxDecimals) {
		if (value == null)
			return "-";
		BigDecimal rounded = BigDecimal.valueOf(value).setScale(maxDecimals, RoundingMode.HALF_EVEN);
		return rounded.signum() == 0 ? "0" : rounded.stripTrailingZeros().toPlainString();
	}

	private static CalibrationCheck ok(String textKey, Object... arguments) {
		return new CalibrationCheck(Level.OK, textKey, arguments);
	}

	private static CalibrationCheck warning(String textKey, Object... arguments) {
		return new CalibrationCheck(Level.WARNING, textKey, arguments);
	}

	private static CalibrationCheck error(String textKey, Object... arguments) {
		return new CalibrationCheck(Level.ERROR, textKey, arguments);
	}

}
