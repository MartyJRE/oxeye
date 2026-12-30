package ninjabrainbot.model.calibration;

/**
 * How the player measures ender eyes, which decides how precise they can be.
 */
public enum CalibrationMethod {

	/** F3+C in the normal game view. */
	NORMAL("normal", 0.02, 0.3, 3.0, 120, 4),
	/** In a tall resolution such as Toolscreen's EyeZoom, with an adjustment for each pixel. */
	ZOOMED("zoomed", 0.003, 0.03, 1.0, 10, 4),
	/** The angle snaps to the steps of the mouse sensitivity. */
	BOAT("boat", 0.0003, 0.02, 1.0, 2, 5);

	public final String id;
	/** Standard deviations outside this range are probably wrong. */
	public final double minUsualSigma;
	public final double maxUsualSigma;
	/** An error this large is a mistake and not imprecision. */
	public final double maxPlausibleError;
	/** Blocks between the throws of the example, so that its certainty is not 100% for precise methods. */
	public final int exampleDistance;
	public final int decimals;

	CalibrationMethod(String id, double minUsualSigma, double maxUsualSigma, double maxPlausibleError, int exampleDistance, int decimals) {
		this.id = id;
		this.minUsualSigma = minUsualSigma;
		this.maxUsualSigma = maxUsualSigma;
		this.maxPlausibleError = maxPlausibleError;
		this.exampleDistance = exampleDistance;
		this.decimals = decimals;
	}

	public static CalibrationMethod fromId(String id) {
		for (CalibrationMethod method : values()) {
			if (method.id.equals(id))
				return method;
		}
		return null;
	}

	public boolean isUsual(double sigma) {
		return minUsualSigma <= sigma && sigma <= maxUsualSigma;
	}

}
