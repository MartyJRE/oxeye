package ninjabrainbot.model.datastate.statistics;

/**
 * How likely a throw is to be mismeasured, according to the robust model.
 */
public class MismeasureProbability {

	/** Averaged over all possible stronghold chunks. */
	public final double overall;
	/** If the stronghold is in the most probable chunk. */
	public final double ifMostProbableChunk;

	MismeasureProbability(double overall, double ifMostProbableChunk) {
		this.overall = overall;
		this.ifMostProbableChunk = ifMostProbableChunk;
	}

}
