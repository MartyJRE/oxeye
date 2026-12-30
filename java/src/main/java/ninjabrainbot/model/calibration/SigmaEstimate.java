package ninjabrainbot.model.calibration;

/**
 * A measured standard deviation with its confidence interval.
 */
public class SigmaEstimate {

	public final double sigma;
	public final double lower;
	public final double upper;

	SigmaEstimate(double sigma, double lower, double upper) {
		this.sigma = sigma;
		this.lower = lower;
		this.upper = upper;
	}

	double relativeWidth() {
		return (upper - lower) / sigma;
	}

}
