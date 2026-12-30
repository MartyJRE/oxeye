package ninjabrainbot.model.calibration;

import java.util.Arrays;

import org.apache.commons.statistics.distribution.ChiSquaredDistribution;
import org.apache.commons.statistics.distribution.TDistribution;

/**
 * Estimators for the guided calibration. They return null if there are too few errors.
 */
class CalibrationStatistics {

	/** Makes the median absolute deviation comparable to a standard deviation. */
	private static final double MAD_TO_SIGMA = 1.4826;

	static double mean(double[] values) {
		return Arrays.stream(values).sum() / values.length;
	}

	static Double median(double[] values) {
		if (values.length == 0)
			return null;
		double[] sorted = values.clone();
		Arrays.sort(sorted);
		int middle = sorted.length / 2;
		return sorted.length % 2 == 1 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2.0;
	}

	/**
	 * Hardly affected by a few mismeasured throws, but much less precise than the usual standard deviation.
	 */
	static Double robustSigma(double[] values, double center) {
		Double median = median(Arrays.stream(values).map(value -> Math.abs(value - center)).toArray());
		return median == null ? null : MAD_TO_SIGMA * median;
	}

	/**
	 * The standard deviation if the errors are known to average zero.
	 */
	static SigmaEstimate sigmaAboutZero(double[] errors, double confidenceLevel) {
		if (errors.length < 2)
			return null;
		return estimate(sumOfSquares(errors, 0), errors.length - 0.5, errors.length, confidenceLevel);
	}

	static SigmaEstimate sigmaAboutMean(double[] errors, double confidenceLevel) {
		if (errors.length < 3)
			return null;
		return estimate(sumOfSquares(errors, mean(errors)), errors.length - 1.5, errors.length - 1, confidenceLevel);
	}

	private static SigmaEstimate estimate(double sumOfSquares, double unbiasedCount, int degreesOfFreedom, double confidenceLevel) {
		ChiSquaredDistribution chiSquared = ChiSquaredDistribution.of(degreesOfFreedom);
		double tail = (1.0 - confidenceLevel) / 2.0;
		double lower = Math.sqrt(sumOfSquares / chiSquared.inverseCumulativeProbability(1.0 - tail));
		double upper = Math.sqrt(sumOfSquares / chiSquared.inverseCumulativeProbability(tail));
		return new SigmaEstimate(Math.sqrt(sumOfSquares / unbiasedCount), lower, upper);
	}

	private static double sumOfSquares(double[] values, double center) {
		double sum = 0;
		for (double value : values)
			sum += (value - center) * (value - center);
		return sum;
	}

	static BiasTest testBias(double[] errors) {
		if (errors.length < 3)
			return null;
		double mean = mean(errors);
		if (mean == 0)
			return new BiasTest(mean, 1.0);
		double standardError = Math.sqrt(sumOfSquares(errors, mean) / (errors.length - 1.0) / errors.length);
		if (standardError == 0)
			return new BiasTest(mean, 0.0);
		return new BiasTest(mean, 2 * TDistribution.of(errors.length - 1).survivalProbability(Math.abs(mean / standardError)));
	}

	/**
	 * Flags mismeasured throws in two stages. The median finds candidates without being affected by them, but is too imprecise for
	 * a verdict: that is how far a throw is from the others, without the candidates.
	 */
	static boolean[] findOutliers(double[] errors, double candidateLimit, double limit, int minErrors) {
		boolean[] isOutlier = new boolean[errors.length];
		if (errors.length < minErrors)
			return isOutlier;
		double median = median(errors);
		double scale = robustSigma(errors, median);
		double[] others = Arrays.stream(errors).filter(error -> Math.abs(error - median) <= candidateLimit * scale).toArray();
		if (scale <= 0 || others.length < 3)
			return isOutlier;
		double mean = mean(others);
		double sigma = Math.sqrt(sumOfSquares(others, mean) / (others.length - 1.0));
		for (int i = 0; i < errors.length; i++)
			isOutlier[i] = sigma > 0 && Math.abs(errors[i] - mean) > limit * sigma;
		return isOutlier;
	}

}
