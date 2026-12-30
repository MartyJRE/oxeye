package ninjabrainbot.model.environmentstate;

/**
 * Parameters of the robust stronghold model: each throw is mismeasured with a small probability, and its error is then a mix of
 * a wide normal distribution and a uniform one.
 */
public class RobustModelSettings {

	public final double mismeasureProbability = 0.03;
	/** Share of the wide normal distribution, the rest is uniform over 360 degrees. */
	public final double wideShare = 0.5;
	public final double wideSigmaMultiple = 10.0;
	public final double minWideSigma = 1.0;

}
