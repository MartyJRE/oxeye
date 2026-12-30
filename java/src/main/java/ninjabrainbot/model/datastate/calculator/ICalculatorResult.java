package ninjabrainbot.model.datastate.calculator;

import java.util.Collections;
import java.util.List;

import ninjabrainbot.event.IDisposable;
import ninjabrainbot.model.datastate.statistics.MismeasureProbability;
import ninjabrainbot.model.datastate.stronghold.Chunk;
import ninjabrainbot.model.datastate.stronghold.ChunkPrediction;

public interface ICalculatorResult extends IDisposable {

	ChunkPrediction getBestPrediction();

	List<ChunkPrediction> getTopPredictions();

	List<Chunk> getTopChunks();

	boolean success();

	/**
	 * Whether the calculation failed because the first eye was thrown too far away from any stronghold, rather than because of a misread.
	 */
	default boolean isFirstThrowTooFarAway() {
		return false;
	}

	/**
	 * How likely each throw in the throw list is to be mismeasured, null for ignored throws. Empty with the classic model.
	 */
	default List<MismeasureProbability> getMismeasureProbabilities() {
		return Collections.emptyList();
	}

	/**
	 * Indices of the throws that are probably mismeasured.
	 */
	default List<Integer> getSuspectedThrows() {
		return Collections.emptyList();
	}

}
