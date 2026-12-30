package ninjabrainbot.model.calibration;

import java.time.Instant;
import java.time.ZoneOffset;

import org.json.JSONObject;

/**
 * A finished calibration, with what it changed.
 */
public class CalibrationRecord {

	/** Seconds since 1970. */
	public final long timestamp;
	public final CalibrationMethod method;
	public final SigmaTarget target;
	public final double sigma;
	public final double previousSigma;
	public final int numberOfThrows;
	/** Null if it was not changed. */
	public final Double crosshairCorrection;
	public final Double previousCrosshairCorrection;

	CalibrationRecord(long timestamp, CalibrationMethod method, SigmaTarget target, double sigma, double previousSigma, int numberOfThrows, Double crosshairCorrection, Double previousCrosshairCorrection) {
		this.timestamp = timestamp;
		this.method = method;
		this.target = target;
		this.sigma = sigma;
		this.previousSigma = previousSigma;
		this.numberOfThrows = numberOfThrows;
		this.crosshairCorrection = crosshairCorrection;
		this.previousCrosshairCorrection = previousCrosshairCorrection;
	}

	/**
	 * Returns null if it is from a version that knows other methods or standard deviations.
	 */
	static CalibrationRecord fromJson(JSONObject json) {
		CalibrationMethod method = CalibrationMethod.fromId(json.getString("method"));
		SigmaTarget target = SigmaTarget.fromId(json.getString("target"));
		if (method == null || target == null)
			return null;
		return new CalibrationRecord(json.getLong("timestamp"), method, target, json.getDouble("sigma"), json.getDouble("previous_sigma"), json.getInt("throws"),
				getDoubleOrNull(json, "crosshair_correction"), getDoubleOrNull(json, "previous_crosshair_correction"));
	}

	private static Double getDoubleOrNull(JSONObject json, String key) {
		return json.has(key) ? json.getDouble(key) : null;
	}

	JSONObject toJson() {
		JSONObject json = new JSONObject();
		json.put("timestamp", timestamp);
		json.put("method", method.id);
		json.put("target", target.id);
		json.put("sigma", sigma);
		json.put("previous_sigma", previousSigma);
		json.put("throws", numberOfThrows);
		// Left out when null
		json.putOpt("crosshair_correction", crosshairCorrection);
		json.putOpt("previous_crosshair_correction", previousCrosshairCorrection);
		return json;
	}

	public String getDate() {
		return Instant.ofEpochSecond(timestamp).atZone(ZoneOffset.UTC).toLocalDate().toString();
	}

}
