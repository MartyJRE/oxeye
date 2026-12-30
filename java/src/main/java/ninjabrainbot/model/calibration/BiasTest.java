package ninjabrainbot.model.calibration;

/**
 * Whether the errors average zero, which is a t-test.
 */
public class BiasTest {

	public final double mean;
	/** How likely a mean this far from zero is by chance. */
	public final double pValue;

	BiasTest(double mean, double pValue) {
		this.mean = mean;
		this.pValue = pValue;
	}

}
