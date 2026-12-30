package ninjabrainbot.model.datastate.calibrator;

/**
 * Why a throw was not added to the calibration.
 */
public class ThrowRejection {

	public enum Reason {
		/** The value is the distance in blocks. */
		MOVED("calibrator.you_moved"),
		/** The value is the vertical angle. */
		LOOKED_BELOW_HORIZON("calibrator.chat.below_horizon"),
		/** The value is the error in degrees. */
		IMPLAUSIBLE_ANGLE("calibrator.chat.implausible"),
		/** The value is the height of the game window. */
		MEASURED_IN_TALL_WINDOW("calibrator.chat.wrong_view");

		final String chatMessageKey;

		Reason(String chatMessageKey) {
			this.chatMessageKey = chatMessageKey;
		}
	}

	public final Reason reason;
	public final double value;

	ThrowRejection(Reason reason, double value) {
		this.reason = reason;
		this.value = value;
	}

}
