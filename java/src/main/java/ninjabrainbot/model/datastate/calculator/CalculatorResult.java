package ninjabrainbot.model.datastate.calculator;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.Objects;

import ninjabrainbot.event.IObservable;
import ninjabrainbot.event.IReadOnlyList;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.common.IPlayerPosition;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.statistics.MismeasureProbability;
import ninjabrainbot.model.datastate.statistics.Posterior;
import ninjabrainbot.model.datastate.stronghold.Chunk;
import ninjabrainbot.model.datastate.stronghold.ChunkPrediction;

public class CalculatorResult implements ICalculatorResult {

	private static final double SUSPICION_THRESHOLD = 0.5;
	// With fewer throws there is no majority to tell which one is wrong
	private static final int MIN_THROWS_FOR_SUSPICION = 3;

	private final ChunkPrediction bestPrediction;
	private final List<Chunk> topChunks;
	private final List<ChunkPrediction> topPredictions;
	private final boolean firstThrowTooFarAway;
	private final List<MismeasureProbability> mismeasureProbabilities = new ArrayList<>();

	public CalculatorResult() {
		bestPrediction = new ChunkPrediction();
		topPredictions = new ArrayList<>();
		topChunks = new ArrayList<>();
		firstThrowTooFarAway = false;
	}

	public CalculatorResult(Posterior posterior, IReadOnlyList<IEnderEyeThrow> eyeThrows, IObservable<IPlayerPosition> playerPosition, int numPredictions, McVersion version) {
		// Find chunk with the largest posterior probability
		Chunk predictedChunk = posterior.getMostProbableChunk();
		bestPrediction = new ChunkPrediction(predictedChunk, playerPosition, version);
		topChunks = createTopChunks(posterior);
		topPredictions = createTopPredictions(playerPosition, numPredictions, version);
		firstThrowTooFarAway = !success() && posterior.isFirstThrowTooFarAway();
		if (!posterior.getMismeasureProbabilities().isEmpty()) {
			Iterator<MismeasureProbability> probabilities = posterior.getMismeasureProbabilities().iterator();
			for (IEnderEyeThrow t : eyeThrows)
				mismeasureProbabilities.add(t.isIgnored() || !probabilities.hasNext() ? null : probabilities.next());
		}
	}

	@Override
	public ChunkPrediction getBestPrediction() {
		return bestPrediction;
	}

	@Override
	public List<ChunkPrediction> getTopPredictions() {
		return topPredictions;
	}

	@Override
	public List<Chunk> getTopChunks() {
		return topChunks;
	}

	@Override
	public boolean success() {
		return bestPrediction.success;
	}

	@Override
	public boolean isFirstThrowTooFarAway() {
		return firstThrowTooFarAway;
	}

	@Override
	public List<MismeasureProbability> getMismeasureProbabilities() {
		return mismeasureProbabilities;
	}

	@Override
	public List<Integer> getSuspectedThrows() {
		List<Integer> suspectedThrows = new ArrayList<>();
		if (!success() || mismeasureProbabilities.stream().filter(Objects::nonNull).count() < MIN_THROWS_FOR_SUSPICION)
			return suspectedThrows;
		for (int i = 0; i < mismeasureProbabilities.size(); i++) {
			if (mismeasureProbabilities.get(i) != null && mismeasureProbabilities.get(i).overall > SUSPICION_THRESHOLD)
				suspectedThrows.add(i);
		}
		return suspectedThrows;
	}

	private List<Chunk> createTopChunks(Posterior posterior) {
		List<Chunk> topChunks = posterior.getChunks();
		topChunks.sort((a, b) -> -Double.compare(a.weight, b.weight));
		return topChunks;
	}

	private List<ChunkPrediction> createTopPredictions(IObservable<IPlayerPosition> playerPosition, int amount, McVersion version) {
		List<ChunkPrediction> topPredictions = new ArrayList<>();
		for (Chunk c : topChunks) {
			topPredictions.add(new ChunkPrediction(c, playerPosition, version));
			if (topPredictions.size() >= amount)
				break;
		}
		return topPredictions;
	}

	@Override
	public void dispose() {
		bestPrediction.dispose();
		if (topPredictions != null)
			for (ChunkPrediction p : topPredictions)
				p.dispose();
	}

}
