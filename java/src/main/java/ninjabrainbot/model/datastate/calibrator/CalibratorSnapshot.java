package ninjabrainbot.model.datastate.calibrator;

import java.util.Collections;
import java.util.List;

import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;

/**
 * What a calibrator has measured at one moment.
 */
public class CalibratorSnapshot {

	public static final CalibratorSnapshot EMPTY = new CalibratorSnapshot(false, Collections.emptyList(), Collections.emptyList(), null, null);

	public final boolean isReadyToCalibrate;
	public final List<IEnderEyeThrow> eyeThrows;
	/** Identifies each throw, also after its angle has been adjusted or others have been removed. */
	public final List<Integer> throwIds;
	/** One for each throw, null until the stronghold has been determined. */
	public final double[] errors;
	/** Why the last throw was not added, null if it was. */
	public final ThrowRejection lastRejection;

	CalibratorSnapshot(boolean isReadyToCalibrate, List<IEnderEyeThrow> eyeThrows, List<Integer> throwIds, double[] errors, ThrowRejection lastRejection) {
		this.isReadyToCalibrate = isReadyToCalibrate;
		this.eyeThrows = Collections.unmodifiableList(eyeThrows);
		this.throwIds = Collections.unmodifiableList(throwIds);
		this.errors = errors;
		this.lastRejection = lastRejection;
	}

}
