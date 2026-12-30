package ninjabrainbot.model.calibration;

import java.util.function.Function;

import ninjabrainbot.io.preferences.FloatPreference;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;

/**
 * The standard deviation setting that a calibration changes.
 */
public enum SigmaTarget {

	SIGMA("sigma", "settings.standard_deviation", preferences -> preferences.sigma),
	SIGMA_ALT("sigma_alt", "settings.alt_standard_deviation", preferences -> preferences.sigmaAlt),
	SIGMA_ZOOMED("sigma_zoomed", "settings.standard_deviation_zoomed", preferences -> preferences.sigmaZoomed),
	SIGMA_BOAT("sigma_boat", "settings.boat_standard_deviation", preferences -> preferences.sigmaBoat);

	public final String id;
	public final String nameKey;
	private final Function<NinjabrainBotPreferences, FloatPreference> preference;

	SigmaTarget(String id, String nameKey, Function<NinjabrainBotPreferences, FloatPreference> preference) {
		this.id = id;
		this.nameKey = nameKey;
		this.preference = preference;
	}

	public static SigmaTarget of(CalibrationMethod method, boolean saveAsAlternative, NinjabrainBotPreferences preferences) {
		if (method == CalibrationMethod.BOAT)
			return SIGMA_BOAT;
		if (saveAsAlternative)
			return SIGMA_ALT;
		return method == CalibrationMethod.ZOOMED && preferences.sigmaByView.get() ? SIGMA_ZOOMED : SIGMA;
	}

	public static SigmaTarget fromId(String id) {
		for (SigmaTarget target : values()) {
			if (target.id.equals(id))
				return target;
		}
		return null;
	}

	public FloatPreference preference(NinjabrainBotPreferences preferences) {
		return preference.apply(preferences);
	}

}
