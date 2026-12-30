package ninjabrainbot.model.calibration;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.stream.IntStream;

/**
 * What the errors measured so far say about the player's standard deviation.
 * <p>
 * The calculator assumes that errors average zero, so an average that is not zero belongs in the standard deviation, unless the
 * crosshair correction is adjusted to remove it.
 */
public class CalibrationAnalysis {

	private static final double CONFIDENCE_LEVEL = 0.75;
	private static final int MIN_THROWS = 20;
	private static final double MAX_RELATIVE_INTERVAL_WIDTH = 0.35;
	private static final double OUTLIER_CANDIDATE_LIMIT = 3.0;
	private static final double OUTLIER_LIMIT = 4.0;
	private static final int MIN_THROWS_FOR_OUTLIERS = 8;
	private static final int MIN_THROWS_FOR_BIAS = 10;
	private static final double BIAS_SIGNIFICANCE = 0.01;
	// The two estimates differ by about 0.95 / sqrt(n) from chance alone, more than 2.58 times that happens 1% of the time
	private static final double DISAGREEMENT_LIMIT = 2.58 * 0.95;

	private static final int REQUIRED_THROWS = findRequiredThrows(false);
	private static final int REQUIRED_THROWS_WITH_BIAS_CORRECTION = findRequiredThrows(true);

	/** One for each error. */
	public final List<ThrowStatus> statuses;
	/** The errors that count. */
	public final double[] acceptedErrors;
	public final boolean isBiasCorrected;
	/** Null if there are too few throws. */
	public final SigmaEstimate estimate;
	/** Null if there are no throws. */
	public final Double robustSigma;
	/** The two estimates differ more than by chance, so some throws are probably mismeasured. */
	public final boolean doEstimatesDisagree;
	/** Null if there are too few throws. */
	public final BiasTest bias;
	public final boolean isBiasSignificant;
	public final int requiredThrows;

	/**
	 * @param choices whether the player wants to include each throw, null to decide automatically
	 */
	public CalibrationAnalysis(double[] errors, List<Boolean> choices, boolean isBiasCorrected) {
		this.isBiasCorrected = isBiasCorrected;
		requiredThrows = isBiasCorrected ? REQUIRED_THROWS_WITH_BIAS_CORRECTION : REQUIRED_THROWS;

		boolean[] isOutlier = CalibrationStatistics.findOutliers(errors, OUTLIER_CANDIDATE_LIMIT, OUTLIER_LIMIT, MIN_THROWS_FOR_OUTLIERS);
		List<ThrowStatus> statuses = new ArrayList<>();
		for (int i = 0; i < errors.length; i++)
			statuses.add(getStatus(i < choices.size() ? choices.get(i) : null, isOutlier[i]));
		this.statuses = Collections.unmodifiableList(statuses);
		acceptedErrors = IntStream.range(0, errors.length).filter(i -> statuses.get(i).counts).mapToDouble(i -> errors[i]).toArray();

		Double median = CalibrationStatistics.median(acceptedErrors);
		estimate = isBiasCorrected ? CalibrationStatistics.sigmaAboutMean(acceptedErrors, CONFIDENCE_LEVEL) : CalibrationStatistics.sigmaAboutZero(acceptedErrors, CONFIDENCE_LEVEL);
		robustSigma = median == null ? null : CalibrationStatistics.robustSigma(acceptedErrors, isBiasCorrected ? median : 0);
		doEstimatesDisagree = estimate != null && robustSigma != null && numberOfAcceptedThrows() >= MIN_THROWS_FOR_OUTLIERS && estimate.sigma > 0 && robustSigma > 0 &&
							  Math.abs(Math.log(robustSigma / estimate.sigma)) > DISAGREEMENT_LIMIT / Math.sqrt(numberOfAcceptedThrows());
		bias = CalibrationStatistics.testBias(acceptedErrors);
		isBiasSignificant = bias != null && numberOfAcceptedThrows() >= MIN_THROWS_FOR_BIAS && bias.pValue < BIAS_SIGNIFICANCE;
	}

	private static ThrowStatus getStatus(Boolean choice, boolean isOutlier) {
		if (choice == null)
			return isOutlier ? ThrowStatus.OUTLIER : ThrowStatus.ACCEPTED;
		if (!choice)
			return ThrowStatus.EXCLUDED;
		return isOutlier ? ThrowStatus.INCLUDED_OUTLIER : ThrowStatus.ACCEPTED;
	}

	/**
	 * The relative width of the interval only depends on the number of throws, so any errors do.
	 */
	private static int findRequiredThrows(boolean isBiasCorrected) {
		int throwCount = MIN_THROWS;
		while (true) {
			double[] errors = IntStream.range(0, throwCount).mapToDouble(i -> i % 2 == 0 ? 1 : -1).toArray();
			SigmaEstimate estimate = isBiasCorrected ? CalibrationStatistics.sigmaAboutMean(errors, CONFIDENCE_LEVEL) : CalibrationStatistics.sigmaAboutZero(errors, CONFIDENCE_LEVEL);
			if (estimate.relativeWidth() <= MAX_RELATIVE_INTERVAL_WIDTH)
				return throwCount;
			throwCount++;
		}
	}

	public int numberOfAcceptedThrows() {
		return acceptedErrors.length;
	}

	public int numberOfOutliers() {
		return (int) statuses.stream().filter(status -> status == ThrowStatus.OUTLIER).count();
	}

	public int numberOfThrowsNeeded() {
		return Math.max(0, requiredThrows - numberOfAcceptedThrows());
	}

	/**
	 * The crosshair correction that makes the errors average zero.
	 */
	public double getCorrectedCrosshair(double currentCorrection) {
		return bias == null ? currentCorrection : Math.max(-1.0, Math.min(1.0, currentCorrection - bias.mean));
	}

}
