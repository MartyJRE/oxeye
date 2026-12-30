package ninjabrainbot.model.datastate.statistics;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HashSet;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.IntStream;

import ninjabrainbot.event.IReadOnlyList;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.divine.IDivineContext;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.ThrowTrust;
import ninjabrainbot.model.datastate.stronghold.Chunk;
import ninjabrainbot.model.datastate.stronghold.Ring;
import ninjabrainbot.model.datastate.stronghold.StrongholdConstants;
import ninjabrainbot.model.environmentstate.RobustModelSettings;
import ninjabrainbot.model.environmentstate.StandardDeviationSettings;
import ninjabrainbot.util.Coords;

public class Posterior {

	private final StandardDeviationSettings standardDeviationSettings;
	private final McVersion version;

	private boolean firstThrowTooFarAway = false;

	final ArrayList<Chunk> chunks;
	private final List<MismeasureProbability> mismeasureProbabilities = new ArrayList<>();

	public Posterior(IReadOnlyList<IEnderEyeThrow> eyeThrows, IDivineContext divineContext, StandardDeviationSettings standardDeviationSettings, boolean useAdvStatistics, McVersion version) {
		this.standardDeviationSettings = standardDeviationSettings;
		this.version = version;
		double sigma0 = eyeThrows.get(0).getStandardDeviation(standardDeviationSettings);
		chunks = new ArrayList<Chunk>();
		double px = eyeThrows.get(0).xInOverworld();
		double pz = eyeThrows.get(0).zInOverworld();
		double maxDist = StrongholdConstants.getMaxDistance(px, pz) / 16.0;
		double maxDist2 = maxDist * maxDist;

		// Exit early if the number of candidate strongholds is too large, as the calculation would be too slow and result in a failure anyway
		if (maxDist * sigma0 > 1000) {
			firstThrowTooFarAway = true;
			return;
		}

		IPrior prior = new RayApproximatedPrior(eyeThrows.get(0), Math.min(1.0, 30 * sigma0) / 180.0 * Math.PI, divineContext, version);
		boolean hasCandidates = false;
		boolean hasCandidatesWithinReach = false;
		for (Chunk c : prior.getChunks()) {
			Chunk clone = c.clone();
			double dx = clone.x - px / 16.0;
			double dz = clone.z - pz / 16.0;
			hasCandidates |= clone.weight > 0;
			if (dx * dx + dz * dz > maxDist2) {
				clone.weight = 0;
			}
			hasCandidatesWithinReach |= clone.weight > 0;
			chunks.add(clone);
		}
		firstThrowTooFarAway = hasCandidates ? !hasCandidatesWithinReach : isOutsideAllRings(px / 16.0, pz / 16.0);
		for (IEnderEyeThrow t : eyeThrows) {
			condition(t);
		}
		if (useAdvStatistics)
			closestStrongholdCondition(eyeThrows.get(0), 0.001);
	}

	private Posterior(StandardDeviationSettings standardDeviationSettings, McVersion version) {
		this.standardDeviationSettings = standardDeviationSettings;
		this.version = version;
		chunks = new ArrayList<>();
	}

	/**
	 * Tolerates mismeasured throws. The error of each throw follows a mix of its normal distribution and a much wider one, and the
	 * candidates are taken from the directions of all throws, so a mismeasured first throw cannot hide the stronghold.
	 */
	public static Posterior createRobust(IReadOnlyList<IEnderEyeThrow> eyeThrows, IDivineContext divineContext, StandardDeviationSettings standardDeviationSettings, boolean useAdvStatistics, McVersion version, RobustModelSettings robustSettings) {
		Posterior posterior = new Posterior(standardDeviationSettings, version);
		posterior.calculateRobust(eyeThrows, divineContext, useAdvStatistics, robustSettings);
		return posterior;
	}

	private void calculateRobust(IReadOnlyList<IEnderEyeThrow> eyeThrows, IDivineContext divineContext, boolean useAdvStatistics, RobustModelSettings robustSettings) {
		IEnderEyeThrow firstThrow = eyeThrows.get(0);
		double px = firstThrow.xInOverworld();
		double pz = firstThrow.zInOverworld();
		double maxDist = StrongholdConstants.getMaxDistance(px, pz) / 16.0;
		if (maxDist * firstThrow.getStandardDeviation(standardDeviationSettings) > 1000) {
			firstThrowTooFarAway = true;
			return;
		}

		List<Chunk> candidates = getCandidatesInDirectionOfAnyThrow(eyeThrows, divineContext);
		// Weights are logarithmic until all throws are included, since the product of several unlikely errors is too small for a double
		double[] logWeights = new double[candidates.size()];
		boolean hasCandidates = false;
		for (int k = 0; k < logWeights.length; k++) {
			Chunk chunk = candidates.get(k);
			double dx = chunk.x - px / 16.0;
			double dz = chunk.z - pz / 16.0;
			boolean isPossible = chunk.weight > 0 && dx * dx + dz * dz <= maxDist * maxDist;
			logWeights[k] = isPossible ? Math.log(chunk.weight) : Double.NEGATIVE_INFINITY;
			hasCandidates |= chunk.weight > 0;
		}
		// Probability that a throw is mismeasured if the stronghold is in a chunk, by throw and chunk
		double[][] mismeasured = new double[eyeThrows.size()][];
		for (int i = 0; i < mismeasured.length; i++)
			mismeasured[i] = addLogLikelihoods(logWeights, candidates, eyeThrows.get(i), robustSettings);

		double maxLogWeight = Arrays.stream(logWeights).max().orElse(Double.NEGATIVE_INFINITY);
		firstThrowTooFarAway = hasCandidates ? maxLogWeight == Double.NEGATIVE_INFINITY : isOutsideAllRings(px / 16.0, pz / 16.0);
		for (int k = 0; k < logWeights.length; k++)
			candidates.get(k).weight = Double.isInfinite(maxLogWeight) || Double.isNaN(maxLogWeight) ? 0 : Math.exp(logWeights[k] - maxLogWeight);

		// Sorted here, so that conditioning on the closest stronghold keeps the order
		List<Integer> order = IntStream.range(0, candidates.size()).boxed().collect(Collectors.toList());
		order.sort((k1, k2) -> Double.compare(candidates.get(k2).weight, candidates.get(k1).weight));
		order.forEach(k -> chunks.add(candidates.get(k)));
		normalize();
		if (useAdvStatistics)
			closestStrongholdCondition(firstThrow, 0.001);

		int mostProbable = -1;
		for (int j = 0; j < chunks.size(); j++) {
			if (mostProbable == -1 || Double.compare(chunks.get(mostProbable).weight, chunks.get(j).weight) < 0)
				mostProbable = j;
		}
		for (double[] mismeasuredByChunk : mismeasured) {
			double overall = 0;
			for (int j = 0; j < chunks.size(); j++)
				overall += chunks.get(j).weight * mismeasuredByChunk[order.get(j)];
			mismeasureProbabilities.add(new MismeasureProbability(overall, mostProbable == -1 ? 0 : mismeasuredByChunk[order.get(mostProbable)]));
		}
	}

	private List<Chunk> getCandidatesInDirectionOfAnyThrow(IReadOnlyList<IEnderEyeThrow> eyeThrows, IDivineContext divineContext) {
		List<Chunk> candidates = new ArrayList<>();
		Set<Long> includedCoords = new HashSet<>();
		for (IEnderEyeThrow t : eyeThrows) {
			double tolerance = Math.min(1.0, 30 * t.getStandardDeviation(standardDeviationSettings)) / 180.0 * Math.PI;
			for (Chunk c : new RayApproximatedPrior(t, tolerance, divineContext, version).getChunks()) {
				if (includedCoords.add((long) c.x << 32 | c.z & 0xFFFFFFFFL))
					candidates.add(c.clone());
			}
		}
		return candidates;
	}

	/**
	 * Returns the probability that the throw is mismeasured, for each chunk.
	 */
	private double[] addLogLikelihoods(double[] logWeights, List<Chunk> candidates, IEnderEyeThrow t, RobustModelSettings robustSettings) {
		double[] mismeasured = new double[logWeights.length];
		double sigma = t.getStandardDeviation(standardDeviationSettings);
		double wideSigma = Math.max(robustSettings.wideSigmaMultiple * sigma, robustSettings.minWideSigma);
		boolean isTrusted = t.trust() == ThrowTrust.TRUSTED;
		for (int k = 0; k < logWeights.length; k++) {
			if (logWeights[k] == Double.NEGATIVE_INFINITY)
				continue;
			Chunk chunk = candidates.get(k);
			double error = getAngleError(chunk, t);
			double logGood = logNormalDensity(error, sigma * sigma + getVarianceFromPositionImprecision(chunk, t));
			if (isTrusted) {
				logWeights[k] += logGood;
				continue;
			}
			double logWide = logOfSum(Math.log(robustSettings.wideShare) + logNormalDensity(error, wideSigma * wideSigma), Math.log(1.0 - robustSettings.wideShare) - Math.log(360.0));
			double logMeasured = Math.log(1.0 - robustSettings.mismeasureProbability) + logGood;
			double logMismeasured = Math.log(robustSettings.mismeasureProbability) + logWide;
			double logLikelihood = logOfSum(logMeasured, logMismeasured);
			logWeights[k] += logLikelihood;
			double probability = Math.exp(logMismeasured - logLikelihood);
			mismeasured[k] = Double.isNaN(probability) ? 0 : probability;
		}
		return mismeasured;
	}

	private static double logNormalDensity(double error, double variance) {
		return -error * error / (2 * variance) - 0.5 * Math.log(2 * Math.PI * variance);
	}

	private static double logOfSum(double logA, double logB) {
		double max = Math.max(logA, logB);
		if (max == Double.NEGATIVE_INFINITY)
			return max;
		return max + Math.log(Math.exp(logA - max) + Math.exp(logB - max));
	}

	/**
	 * One for each throw with the robust model, empty with the classic one.
	 */
	public List<MismeasureProbability> getMismeasureProbabilities() {
		return mismeasureProbabilities;
	}

	public void condition(IEnderEyeThrow t) {
		// Update weights
		chunks.forEach((chunk) -> updateConditionalProbability(chunk, t));
		normalize();
	}

	/**
	 * Returns the closest distance to any chunk that has a stronghold with
	 * probability greater than the given tolerance.
	 */
	public double getMinDistance(double tolerance, IEnderEyeThrow position) {
		return getClosestPossibleChunk(tolerance, position).getOverworldDistance(version, position);
	}

	/**
	 * Returns the closest chunk that has a stronghold with probability greater than
	 * the given tolerance.
	 */
	public Chunk getClosestPossibleChunk(double tolerance, IEnderEyeThrow position) {
		Chunk closest = null;
		double minDist = Double.POSITIVE_INFINITY;
		for (Chunk c : chunks) {
			if (c.weight > tolerance) {
				double dist = c.getOverworldDistance(version, position);
				if (dist < minDist) {
					minDist = dist;
					closest = c;
				}
			}
		}
		return closest;
	}

	public Chunk getMostProbableChunk() {
		Optional<Chunk> prediction = getChunks().stream().max(Comparator.comparingDouble((chunk) -> chunk.weight));
		try {
			return prediction.get();
		} catch (Exception e) {
			return new Chunk(0, 0);
		}
	}

	private void updateConditionalProbability(Chunk chunk, IEnderEyeThrow t) {
		double delta = getAngleError(chunk, t);
		double s1 = t.getStandardDeviation(standardDeviationSettings);
		double v = s1 * s1 + getVarianceFromPositionImprecision(chunk, t);
		chunk.weight *= Math.exp(-delta * delta / (2 * v));
	}

	private double getAngleError(Chunk chunk, IEnderEyeThrow t) {
		double deltax = chunk.x * 16 + StrongholdConstants.getStrongholdChunkCoord(version) - t.xInOverworld();
		double deltaz = chunk.z * 16 + StrongholdConstants.getStrongholdChunkCoord(version) - t.zInOverworld();
		double gamma = -180 / Math.PI * Math.atan2(deltax, deltaz); // mod 360 necessary?
		double delta = Math.abs((gamma - t.horizontalAngle()) % 360.0);
		return Math.min(delta, 360.0 - delta);
	}

	private double getVarianceFromPositionImprecision(Chunk chunk, IEnderEyeThrow t) {
		double deltax = chunk.x * 16 + StrongholdConstants.getStrongholdChunkCoord(version) - t.xInOverworld();
		double deltaz = chunk.z * 16 + StrongholdConstants.getStrongholdChunkCoord(version) - t.zInOverworld();
		return getVarianceFromPositionImprecision(deltax * deltax + deltaz * deltaz, t.xInOverworld(), t.zInOverworld());
	}

	private double getVarianceFromPositionImprecision(double distance2, double throwX, double throwZ) {
		// Check if the throw was against a block corner
		if ((Math.abs(throwX - Math.floor(throwX) - 0.3) < 1e-6 || Math.abs(throwX - Math.floor(throwX) - 0.7) < 1e-6) &&
			(Math.abs(throwZ - Math.floor(throwZ) - 0.3) < 1e-6 || Math.abs(throwZ - Math.floor(throwZ) - 0.7) < 1e-6)) {
			return 0;
		}
		// Assume the error is uniformly distributed for simplicity
		double maxLateralError = 0.005 * Math.sqrt(2) * 180 / Math.PI;
		return maxLateralError * maxLateralError / distance2 / 6; // Variance for uniform distribution
	}

	private void normalize() {
		double weightSum = 0.0;
		for (Chunk chunk : chunks) {
			weightSum += chunk.weight;
		}
		if (!Double.isFinite(weightSum)) {
			chunks.forEach((chunk) -> chunk.weight = 0);
			return;
		}
		// All weights are zero when the throws contradict every chunk, keep them so the result is a failure instead of NaN
		if (!(weightSum > 0))
			return;
		final double totalWeight = weightSum;
		chunks.forEach((chunk) -> chunk.weight /= totalWeight);
	}

	private static boolean isOutsideAllRings(double chunkX, double chunkZ) {
		return Math.sqrt(chunkX * chunkX + chunkZ * chunkZ) > Ring.get(StrongholdConstants.numRings - 1).outerRadiusPostSnapping;
	}

	/**
	 * Whether no stronghold that could be the closest one is within reach of the first throw. Only meaningful if no stronghold was found.
	 */
	public boolean isFirstThrowTooFarAway() {
		return firstThrowTooFarAway;
	}

	public List<Chunk> getChunks() {
		return chunks;
	}

	/**
	 * Conditions all chunk weights on the fact that the stronghold is closer than
	 * any other stronghold. This action is relatively costly, and is approximated
	 * for all chunks below the given threshold.
	 *
	 * @param probabilityTheshold
	 */
	private void closestStrongholdCondition(IEnderEyeThrow t, double probabilityTheshold) {
		// Update weights
		chunks.sort((c1, c2) -> -Double.compare(c1.weight, c2.weight));
		double totalClosestStrongholdProbability = 0;
		int samples = 0;
		for (int i = 0; i < chunks.size(); i++) {
			Chunk c = chunks.get(i);
			if (Ring.get(Math.sqrt(c.x * c.x + c.z * c.z)) == null) {
				// No stronghold can be outside every ring, and these chunks say nothing about the average for the others
				c.weight = 0;
				continue;
			}
			if (i < 100 || c.weight > probabilityTheshold) {
				double a = closestStrongholdCondition(c, t);
				totalClosestStrongholdProbability += a;
				samples++;
			} else {
				c.weight *= totalClosestStrongholdProbability / samples; // Approximation, no need to be precise for chunks that dont matter
			}
		}
		normalize();
	}

	final int K = 7;

	private double closestStrongholdCondition(Chunk chunk, IEnderEyeThrow t) {
		double closestStrongholdProbability = 1;
		double deltax = chunk.x + (StrongholdConstants.getStrongholdChunkCoord(version) - t.xInOverworld()) / 16.0;
		double deltaz = chunk.z + (StrongholdConstants.getStrongholdChunkCoord(version) - t.zInOverworld()) / 16.0;
		double r_p = Math.sqrt(t.xInOverworld() * t.xInOverworld() + t.zInOverworld() * t.zInOverworld()) / 16.0;
		double d_i = Math.sqrt(deltax * deltax + deltaz * deltaz);
		double phi_prime = Coords.getPhi(chunk.x, chunk.z);
		double phi_p = Coords.getPhi(t.xInOverworld(), t.zInOverworld());
		double maxDist = StrongholdConstants.getMaxDistance(t.xInOverworld(), t.zInOverworld()) / 16.0;
		double stronghold_r_min = r_p - maxDist;
		double stronghold_r_max = r_p + maxDist;
		Ring ring_chunk = Ring.get(Math.sqrt(chunk.x * chunk.x + chunk.z * chunk.z));
		if (ring_chunk == null) {
			chunk.weight = 0;
			return 0;
		}
		for (int i = 0; i < StrongholdConstants.numRings; i++) {
			Ring ring = Ring.get(i);
			if (stronghold_r_max < ring.innerRadius || stronghold_r_min > ring.outerRadius)
				continue;
			boolean sameRing = ring_chunk.ring == ring.ring;
			double ak = ring_chunk.innerRadius;
			double dphi = sameRing ? (2.0 / (2.0 * K + 1) * 15 * Math.sqrt(2) / ak) : (2.0 / (2.0 * K + 1) * Math.PI / ring.numStrongholds);
			for (int l = 0; l < ring.numStrongholds; l++) {
				if (sameRing && l == 0) {
					continue;
				}
				double integral = integral(ring, l, phi_prime, dphi, phi_p, r_p, d_i, sameRing);
				closestStrongholdProbability *= 1.0 - integral;
			}
		}
		chunk.weight *= closestStrongholdProbability;
		return closestStrongholdProbability;
	}

	private double integral(Ring ring, int l, double phi_prime, double dphi, double phi_p, double r_p, double d_i, boolean sameRingAsChunk) {
		double phi_prime_l_mu = phi_prime + (l * 2 * Math.PI / ring.numStrongholds);
		double pdfint = 0;
		double integral = 0;
		for (int k = -K; k <= K; k++) {
			double delta_phi = k * dphi;
			double pdf = 0;
			if (sameRingAsChunk) {
				pdf = Math.pow(1 + delta_phi * ring.innerRadius / (15 * Math.sqrt(2)), 4.5) * Math.pow(1 - delta_phi * ring.innerRadius / (15 * Math.sqrt(2)), 4.5);
			} else {
				pdf = 1;
			}
			pdfint += pdf * dphi;
			double phi_prime_l = phi_prime_l_mu + k * dphi;
			double gamma = phi_p - phi_prime_l;
			double sin_beta = r_p / d_i * Math.sin(gamma);
			if (sin_beta < 1.0 && sin_beta > -1.0) {
				// Intersections of the ray at angle phi_prime_l with the circle of radius d_i around the player, without dividing by sin(gamma) (0/0 when gamma = 0)
				double halfChord = d_i * Math.sqrt(1.0 - sin_beta * sin_beta);
				double R0 = r_p * Math.cos(gamma) - halfChord;
				double R1 = r_p * Math.cos(gamma) + halfChord;
				if (R1 > ring.outerRadiusPostSnapping)
					R1 = ring.outerRadiusPostSnapping;
				if (R0 < ring.innerRadiusPostSnapping)
					R0 = ring.innerRadiusPostSnapping;
				if (R0 > ring.outerRadiusPostSnapping)
					R0 = ring.outerRadiusPostSnapping;
				if (R1 < ring.innerRadiusPostSnapping)
					R1 = ring.innerRadiusPostSnapping;
				integral += pdf * (ApproximatedDensity.cumulativePolar(R1) - ApproximatedDensity.cumulativePolar(R0)) * dphi / ring.numStrongholds;
			} // else integrand is 0
		}
		integral /= pdfint;
		if (integral > 1.0)
			integral = 1.0;
		return integral;
	}

}
