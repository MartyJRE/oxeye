package ninjabrainbot.model.calibration;

import ninjabrainbot.util.I18n;

/**
 * Whether a setting fits how the player is going to measure.
 */
public class CalibrationCheck {

	public enum Level {
		OK, WARNING,
		/** The calibration would be wrong. */
		ERROR
	}

	public final Level level;
	public final String textKey;
	private final Object[] arguments;

	CalibrationCheck(Level level, String textKey, Object... arguments) {
		this.level = level;
		this.textKey = textKey;
		this.arguments = arguments;
	}

	public String getText() {
		return I18n.get(textKey, arguments);
	}

}
