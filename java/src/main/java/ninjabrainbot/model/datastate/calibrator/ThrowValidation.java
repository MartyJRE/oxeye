package ninjabrainbot.model.datastate.calibrator;

/**
 * What a throw has to fulfil to be added to the guided calibration.
 */
public class ThrowValidation {

	final double maxPlausibleError;
	/**
	 * Throws in a tall window are only rejected when measuring in the normal view. The other way round proves nothing, since
	 * EyeZoom does not change the window.
	 */
	final boolean isMeasuredInNormalView;

	public ThrowValidation(double maxPlausibleError, boolean isMeasuredInNormalView) {
		this.maxPlausibleError = maxPlausibleError;
		this.isMeasuredInNormalView = isMeasuredInNormalView;
	}

}
