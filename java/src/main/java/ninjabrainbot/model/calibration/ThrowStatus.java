package ninjabrainbot.model.calibration;

/**
 * How a measured throw enters the standard deviation.
 */
public enum ThrowStatus {
	ACCEPTED("calibrator.status.accepted", true),
	/** Looks mismeasured, so it is left out. */
	OUTLIER("calibrator.status.outlier", false),
	/** Left out by the player. */
	EXCLUDED("calibrator.status.excluded", false),
	/** Looks mismeasured, but the player keeps it. */
	INCLUDED_OUTLIER("calibrator.status.included_outlier", true);

	public final String textKey;
	public final boolean counts;

	ThrowStatus(String textKey, boolean counts) {
		this.textKey = textKey;
		this.counts = counts;
	}
}
