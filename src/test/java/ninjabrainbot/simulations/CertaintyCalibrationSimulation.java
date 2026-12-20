package ninjabrainbot.simulations;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Random;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;

import ninjabrainbot.event.ObservableField;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.calculator.Calculator;
import ninjabrainbot.model.datastate.calculator.ICalculatorResult;
import ninjabrainbot.model.datastate.common.DetachedDomainModel;
import ninjabrainbot.model.datastate.common.IOverworldPosition;
import ninjabrainbot.model.datastate.divine.DivineContext;
import ninjabrainbot.model.datastate.divine.IDivineContext;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.statistics.ApproximatedDensity;
import ninjabrainbot.model.datastate.stronghold.Chunk;
import ninjabrainbot.model.datastate.stronghold.StrongholdConstants;
import ninjabrainbot.model.domainmodel.IListComponent;
import ninjabrainbot.model.domainmodel.ListComponent;
import ninjabrainbot.model.environmentstate.CalculatorSettings;
import ninjabrainbot.model.environmentstate.StandardDeviationSettings;
import ninjabrainbot.util.Logger;
import ninjabrainbot.util.TestEnderEyeThrow;

/**
 * Checks whether the certainty shown for the best prediction is calibrated, i.e. whether predictions shown with
 * certainty p are correct a fraction p of the time. Strongholds are generated with the same algorithm as Minecraft
 * (all rings, independent radius per stronghold, biome snapping with every biome valid).
 */
public class CertaintyCalibrationSimulation {

	private static final int ITERATIONS = 4000;
	private static final long SEED = 1234567L;
	private static final double MAX_PLAYER_DISTANCE = 3000;
	private static final McVersion VERSION = McVersion.PRE_119;
	private static final int BUCKETS = 10;

	public static void main(String[] args) throws Exception {
		Logger.enabled = false;
		ApproximatedDensity.density(0, 0);
		int iterations = args.length > 0 ? Integer.parseInt(args[0]) : ITERATIONS;

		double[][] sigmas = { { 0.01, 0.01 }, { 0.03, 0.03 }, { 0.1, 0.1 }, { 0.03, 0.1 }, { 0.1, 0.03 } };
		ExecutorService executor = Executors.newFixedThreadPool(Runtime.getRuntime().availableProcessors());
		long t0 = System.currentTimeMillis();
		for (int eyes = 1; eyes <= 3; eyes++) {
			for (double[] sigma : sigmas) {
				Scenario scenario = new Scenario(eyes, sigma[0], sigma[1]);
				List<Future<Sample>> futures = new ArrayList<>();
				for (int i = 0; i < iterations; i++) {
					long seed = SEED + 1000003L * i + 7919L * eyes;
					futures.add(executor.submit(() -> scenario.run(new Random(seed))));
				}
				List<Sample> samples = new ArrayList<>();
				for (Future<Sample> f : futures)
					samples.add(f.get());
				printReport(scenario, samples);
			}
		}
		executor.shutdown();
		System.out.printf(Locale.US, "Total time: %.1f s%n", (System.currentTimeMillis() - t0) / 1000.0);
	}

	private static class Sample {
		final double certainty;
		final boolean hit;
		final boolean failed;
		final boolean targetChanged;

		Sample(double certainty, boolean hit, boolean failed, boolean targetChanged) {
			this.certainty = certainty;
			this.hit = hit;
			this.failed = failed;
			this.targetChanged = targetChanged;
		}
	}

	private static class Scenario {
		final int eyes;
		final double sigmaTrue;
		final double sigmaSetting;
		final ThreadLocal<Calculator> calculator;
		final ThreadLocal<IDivineContext> divineContext = ThreadLocal.withInitial(() -> new DivineContext(new DetachedDomainModel()));

		Scenario(int eyes, double sigmaTrue, double sigmaSetting) {
			this.eyes = eyes;
			this.sigmaTrue = sigmaTrue;
			this.sigmaSetting = sigmaSetting;
			StandardDeviationSettings s = new StandardDeviationSettings(sigmaSetting, sigmaSetting, sigmaSetting, sigmaSetting);
			calculator = ThreadLocal.withInitial(() -> new Calculator(new CalculatorSettings(true, VERSION), s));
		}

		Sample run(Random random) {
			Chunk[] strongholds = generateStrongholds(random);
			double r = random.nextDouble() * MAX_PLAYER_DISTANCE;
			double phi = random.nextDouble() * 2 * Math.PI;
			double x = r * Math.sin(phi);
			double z = r * Math.cos(phi);

			IListComponent<IEnderEyeThrow> throwSet = new ListComponent<>("throw_list", new DetachedDomainModel(), 10);
			Chunk target = null;
			boolean targetChanged = false;
			for (int i = 0; i < eyes; i++) {
				if (i > 0) {
					double throwPhi = Math.toRadians(throwSet.get(i - 1).horizontalAngle());
					double sideways = (20 + random.nextDouble() * 280) * (random.nextBoolean() ? 1 : -1);
					x += Math.cos(throwPhi) * sideways;
					z += Math.sin(throwPhi) * sideways;
				}
				double px = round2(x);
				double pz = round2(z);
				Chunk closest = getClosestStronghold(strongholds, new TestEnderEyeThrow(px, pz, 0, sigmaSetting));
				if (target == null)
					target = closest;
				else if (!target.equals(closest))
					targetChanged = true;
				double dx = closest.x * 16 + StrongholdConstants.getStrongholdChunkCoord(VERSION) - px;
				double dz = closest.z * 16 + StrongholdConstants.getStrongholdChunkCoord(VERSION) - pz;
				double trueAngle = -Math.toDegrees(Math.atan2(dx, dz));
				double measuredAngle = round2(trueAngle + random.nextGaussian() * sigmaTrue);
				throwSet.add(new TestEnderEyeThrow(px, pz, measuredAngle, sigmaSetting));
			}

			ICalculatorResult result = calculator.get().triangulate(throwSet, new ObservableField<>(throwSet.get(eyes - 1).getPlayerPosition()), divineContext.get());
			boolean failed = !result.success();
			double certainty = failed ? 0 : result.getBestPrediction().chunk.weight;
			boolean hit = !failed && result.getBestPrediction().chunk.equals(target);
			result.dispose();
			return new Sample(certainty, hit, failed, targetChanged);
		}

		@Override
		public String toString() {
			return String.format(Locale.US, "%d eye(s), sigma_true=%.2f, sigma_setting=%.2f", eyes, sigmaTrue, sigmaSetting);
		}
	}

	private static double round2(double v) {
		return Math.round(v * 100.0) / 100.0;
	}

	/**
	 * Same algorithm as Minecraft's ChunkGenerator.generateRingPositions (1.18), assuming every biome is a valid
	 * stronghold biome.
	 */
	static Chunk[] generateStrongholds(Random random) {
		int distance = StrongholdConstants.distParam;
		int count = StrongholdConstants.numStrongholds;
		int spread = 3;
		Chunk[] strongholds = new Chunk[count];
		double angle = random.nextDouble() * Math.PI * 2.0;
		int ringPosition = 0;
		int ring = 0;
		for (int i = 0; i < count; i++) {
			double d = (4 * distance + distance * ring * 6) + (random.nextDouble() - 0.5) * (distance * 2.5);
			int cx = (int) Math.round(Math.cos(angle) * d);
			int cz = (int) Math.round(Math.sin(angle) * d);
			strongholds[i] = new Chunk(snap(cx, random), snap(cz, random));
			angle += Math.PI * 2.0 / spread;
			ringPosition++;
			if (ringPosition == spread) {
				ring++;
				ringPosition = 0;
				spread += 2 * spread / (ring + 1);
				spread = Math.min(spread, count - i);
				angle += random.nextDouble() * Math.PI * 2.0;
			}
		}
		return strongholds;
	}

	/**
	 * findBiomeHorizontal with radius 112 picks a uniformly random valid quart position in the square around the chunk
	 * center. Axes are independent when all biomes are valid.
	 */
	private static int snap(int chunk, Random random) {
		int quart = (chunk * 16 + 8) >> 2;
		int offset = random.nextInt(57) - 28;
		return (quart + offset) >> 2;
	}

	private static Chunk getClosestStronghold(Chunk[] strongholds, IOverworldPosition position) {
		Chunk closestStronghold = null;
		double minDistance = Double.MAX_VALUE;
		for (Chunk stronghold : strongholds) {
			double dx = stronghold.x * 16 + StrongholdConstants.getStrongholdChunkCoord(VERSION) - position.xInOverworld();
			double dz = stronghold.z * 16 + StrongholdConstants.getStrongholdChunkCoord(VERSION) - position.zInOverworld();
			double distance = dx * dx + dz * dz;
			if (distance < minDistance) {
				minDistance = distance;
				closestStronghold = stronghold;
			}
		}
		return closestStronghold;
	}

	private static void printReport(Scenario scenario, List<Sample> samples) {
		int[] count = new int[BUCKETS];
		double[] certaintySum = new double[BUCKETS];
		int[] hits = new int[BUCKETS];
		double brier = 0;
		int failures = 0;
		int targetChanges = 0;
		int failuresWithSameTarget = 0;
		int totalHits = 0;
		double totalCertainty = 0;
		for (Sample s : samples) {
			if (s.targetChanged)
				targetChanges++;
			if (s.failed) {
				if (!s.targetChanged)
					failuresWithSameTarget++;
				failures++;
				continue;
			}
			int b = Math.min(BUCKETS - 1, (int) (s.certainty * BUCKETS));
			count[b]++;
			certaintySum[b] += s.certainty;
			hits[b] += s.hit ? 1 : 0;
			totalHits += s.hit ? 1 : 0;
			totalCertainty += s.certainty;
			double e = s.certainty - (s.hit ? 1 : 0);
			brier += e * e;
		}
		int n = samples.size() - failures;
		double ece = 0;
		System.out.println("=== " + scenario + " ===");
		System.out.println("  bucket     count  mean_cert  hit_rate  +-2se");
		for (int b = 0; b < BUCKETS; b++) {
			if (count[b] == 0)
				continue;
			double meanCertainty = certaintySum[b] / count[b];
			double hitRate = (double) hits[b] / count[b];
			double se = Math.sqrt(Math.max(meanCertainty * (1 - meanCertainty), 1e-9) / count[b]);
			ece += (double) count[b] / n * Math.abs(meanCertainty - hitRate);
			System.out.printf(Locale.US, "  %3d-%3d%%  %6d     %6.3f    %6.3f  %6.3f%n", b * 10, b * 10 + 10, count[b], meanCertainty, hitRate, 2 * se);
		}
		System.out.printf(Locale.US, "  n=%d failed=%d (same target: %d) targetChanged=%d  mean_cert=%.3f hit_rate=%.3f  Brier=%.4f  ECE=%.4f%n%n", n, failures, failuresWithSameTarget, targetChanges, totalCertainty / n,
				(double) totalHits / n, brier / n, ece);
	}

}
