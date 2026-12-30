package ninjabrainbot.model.datastate.endereye;

/**
 * Represents an eye of ender throw.
 */
public abstract class EnderEyeThrow implements IEnderEyeThrow, Cloneable {

	protected final double x, z, horizontalAngleWithoutCorrection, verticalAngle;
	// Only changed on copies, a throw is immutable once it has been handed out
	private double correction;
	private int correctionIncrements;
	private int correctionHalfSteps;
	private ThrowTrust trust = ThrowTrust.AUTO;
	private boolean zoomed;
	private Double gameHeight;
	private Double gameFov;

	protected EnderEyeThrow(double x, double z, double horizontalAngle, double verticalAngle, double correction, int correctionIncrements) {
		this.x = x;
		this.z = z;
		this.horizontalAngleWithoutCorrection = clampToPlusMinus180Degrees(horizontalAngle);
		this.verticalAngle = verticalAngle;
		this.correction = correction;
		this.correctionIncrements = correctionIncrements;
	}

	protected EnderEyeThrow copy() {
		try {
			return (EnderEyeThrow) clone();
		} catch (CloneNotSupportedException e) {
			throw new AssertionError(e);
		}
	}

	@Override
	public IEnderEyeThrow withCorrection(double correction, int correctionIncrements) {
		EnderEyeThrow copy = copy();
		copy.correction = correction;
		copy.correctionIncrements = correctionIncrements;
		return copy;
	}

	@Override
	public IEnderEyeThrow withHalfStepCorrection(double correction, int correctionIncrements, int correctionHalfSteps) {
		EnderEyeThrow copy = (EnderEyeThrow) withCorrection(correction, correctionIncrements);
		copy.correctionHalfSteps = correctionHalfSteps;
		return copy;
	}

	@Override
	public int correctionHalfSteps() {
		return correctionHalfSteps;
	}

	public EnderEyeThrow withGameView(Double gameHeight, Double gameFov) {
		EnderEyeThrow copy = copy();
		copy.gameHeight = gameHeight;
		copy.gameFov = gameFov;
		return copy;
	}

	public EnderEyeThrow withZoomed(boolean zoomed) {
		EnderEyeThrow copy = copy();
		copy.zoomed = zoomed;
		return copy;
	}

	@Override
	public boolean isZoomed() {
		return zoomed;
	}

	@Override
	public Double gameHeight() {
		return gameHeight;
	}

	@Override
	public Double gameFov() {
		return gameFov;
	}

	@Override
	public ThrowTrust trust() {
		return trust;
	}

	@Override
	public IEnderEyeThrow withTrust(ThrowTrust trust) {
		EnderEyeThrow copy = copy();
		copy.trust = trust;
		return copy;
	}

	@Override
	public final double verticalAngle() {
		return verticalAngle;
	}


	@Override
	public String toString() {
		return "x=" + x + ", z=" + z + ", alpha=" + horizontalAngleWithoutCorrection;
	}

	@Override
	public double xInOverworld() {
		return x;
	}

	@Override
	public double zInOverworld() {
		return z;
	}

	@Override
	public double horizontalAngle() {
		return horizontalAngleWithoutCorrection + correction;
	}

	@Override
	public double correction() {
		return correction;
	}

	@Override
	public int correctionIncrements() {
		return correctionIncrements;
	}

	@Override
	public double horizontalAngleWithoutCorrection() {
		return horizontalAngleWithoutCorrection;
	}

	private static double clampToPlusMinus180Degrees(double angleInDegrees) {
		angleInDegrees %= 360.0;
		if (angleInDegrees < -180.0) {
			angleInDegrees += 360.0;
		} else if (angleInDegrees > 180.0) {
			angleInDegrees -= 360.0;
		}
		return angleInDegrees;
	}

	protected static double getCorrectedHorizontalAngle(double alpha, double crosshairCorrection) {
		alpha += crosshairCorrection;

		// Caused by rounding in client-bound move entity packets
		alpha -= 0.000824 * Math.sin((alpha + 45) * Math.PI / 180.0);

		return alpha;
	}

}
