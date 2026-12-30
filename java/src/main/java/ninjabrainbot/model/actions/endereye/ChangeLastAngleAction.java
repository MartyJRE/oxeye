package ninjabrainbot.model.actions.endereye;

import ninjabrainbot.event.IObservable;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.model.actions.IAction;
import ninjabrainbot.model.datastate.IDataState;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.domainmodel.IListComponent;

public class ChangeLastAngleAction implements IAction {

	// Four times the height of a 1080p display
	private static final double MIN_TALL_HEIGHT = 4320;

	private final IListComponent<IEnderEyeThrow> throwList;
	private final IObservable<Boolean> locked;
	private final NinjabrainBotPreferences preferences;
	private final int correctionIncrements;
	private final int halfSteps;

	public ChangeLastAngleAction(IDataState dataState, NinjabrainBotPreferences preferences, int correctionIncrements) {
		this(dataState.getThrowList(), dataState.locked(), preferences, correctionIncrements);
	}

	public ChangeLastAngleAction(IListComponent<IEnderEyeThrow> throwList, IObservable<Boolean> locked, NinjabrainBotPreferences preferences, int correctionIncrements) {
		this(throwList, locked, preferences, correctionIncrements, 0);
	}

	private ChangeLastAngleAction(IListComponent<IEnderEyeThrow> throwList, IObservable<Boolean> locked, NinjabrainBotPreferences preferences, int correctionIncrements, int halfSteps) {
		this.throwList = throwList;
		this.locked = locked;
		this.preferences = preferences;
		this.correctionIncrements = correctionIncrements;
		this.halfSteps = halfSteps;
	}

	public static ChangeLastAngleAction byHalfSteps(IDataState dataState, NinjabrainBotPreferences preferences, int halfSteps) {
		return new ChangeLastAngleAction(dataState.getThrowList(), dataState.locked(), preferences, 0, halfSteps);
	}

	@Override
	public void execute() {
		if (locked.get())
			return;

		if (throwList.size() == 0)
			return;

		IEnderEyeThrow lastThrow = throwList.get(throwList.size() - 1);
		double step = getStepInDegrees(lastThrow);
		double change = step * correctionIncrements;
		if (halfSteps != 0)
			change += step * 0.5 * halfSteps;
		IEnderEyeThrow newThrow = lastThrow.withHalfStepCorrection(lastThrow.correction() + change, lastThrow.correctionIncrements() + correctionIncrements, lastThrow.correctionHalfSteps() + halfSteps);

		throwList.replace(lastThrow, newThrow);
	}

	private double getStepInDegrees(IEnderEyeThrow eyeThrow) {
		switch (preferences.angleAdjustmentType.get()) {
			case TALL:
				return getAngleOfOnePixel(eyeThrow);
			case CUSTOM:
				return preferences.customAdjustment.get();
			default:
				return 0.01;
		}
	}

	private double getAngleOfOnePixel(IEnderEyeThrow eyeThrow) {
		double fov = preferences.gameFov.get();
		boolean useDetected = preferences.autoDetectGameView.get();
		if (useDetected && eyeThrow.gameFov() != null && eyeThrow.gameFov() > 0 && eyeThrow.gameFov() < 180)
			fov = eyeThrow.gameFov();
		// Toolscreen's EyeZoom does not change the window, so a normal height says nothing about how the throw was measured
		double height = preferences.resolutionHeight.get();
		if (useDetected && eyeThrow.gameHeight() != null && eyeThrow.gameHeight() >= MIN_TALL_HEIGHT)
			height = eyeThrow.gameHeight();

		final double toRad = Math.PI / 180.0;
		return Math.atan(2 * Math.tan(fov / 2.0 * toRad) / height) / Math.cos(eyeThrow.verticalAngle() * toRad) / toRad;
	}

}
