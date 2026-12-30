package ninjabrainbot.model.calibration;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.BooleanSupplier;

import ninjabrainbot.event.IDisposable;
import ninjabrainbot.event.ISubscribable;
import ninjabrainbot.event.ObservableProperty;
import ninjabrainbot.event.Subscription;
import ninjabrainbot.io.GameKey;
import ninjabrainbot.io.gameview.IGameViewProvider;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.enums.AngleAdjustmentType;
import ninjabrainbot.model.calibration.CalibrationCheck.Level;
import ninjabrainbot.model.datastate.calibrator.Calibrator;
import ninjabrainbot.model.datastate.calibrator.CalibratorSnapshot;
import ninjabrainbot.model.datastate.calibrator.ICalibratorFactory;
import ninjabrainbot.util.Logger;

/**
 * The steps of the guided calibration, independent of how they are shown.
 */
public class CalibrationWizard implements IDisposable {

	public enum Step {
		METHOD("calibrator.step.method"), CHECKLIST("calibrator.step.checklist"), MEASURE("calibrator.step.measure"), REVIEW("calibrator.step.review");

		public final String nameKey;

		Step(String nameKey) {
			this.nameKey = nameKey;
		}
	}

	private final NinjabrainBotPreferences preferences;
	private final IGameViewProvider gameViewProvider;
	private final BooleanSupplier isBoatAngleKnown;
	private final ICalibratorFactory calibratorFactory;
	private final CalibrationHistory history;

	private final ObservableProperty<CalibrationWizard> whenModified = new ObservableProperty<>();

	private Step step = Step.METHOD;
	// Null while the player has not chosen one, the suggestion is used
	private CalibrationMethod chosenMethod;
	private boolean isSavedAsAlternative = false;
	private boolean isChecklistIgnored = false;

	private Calibrator calibrator;
	private Subscription calibratorSubscription;
	private String startError;
	private final Map<Integer, Boolean> choiceByThrowId = new HashMap<>();
	private boolean isBiasCorrected = false;
	private boolean isUnusualSigmaConfirmed = false;

	private String cachedExampleKey;
	private double[] cachedExample;

	public CalibrationWizard(NinjabrainBotPreferences preferences, IGameViewProvider gameViewProvider, BooleanSupplier isBoatAngleKnown, ICalibratorFactory calibratorFactory, CalibrationHistory history) {
		this.preferences = preferences;
		this.gameViewProvider = gameViewProvider;
		this.isBoatAngleKnown = isBoatAngleKnown;
		this.calibratorFactory = calibratorFactory;
		this.history = history;
	}

	/**
	 * Can be notified by any thread.
	 */
	public ISubscribable<CalibrationWizard> whenModified() {
		return whenModified;
	}

	private void setStep(Step step) {
		this.step = step;
		whenModified.notifySubscribers(this);
	}

	public Step getStep() {
		return step;
	}

	public CalibrationHistory getHistory() {
		return history;
	}

	public void restore(CalibrationRecord record) {
		history.restore(record, preferences);
		whenModified.notifySubscribers(this);
	}

	// Method

	private CalibrationChecklist createChecklist() {
		return new CalibrationChecklist(preferences, gameViewProvider.current(), gameViewProvider.displayHeight());
	}

	public CalibrationCheck getReasonForSuggestion() {
		return createChecklist().getReasonForSuggestion(isBoatAngleKnown.getAsBoolean());
	}

	public CalibrationMethod getMethod() {
		return chosenMethod != null ? chosenMethod : createChecklist().getSuggestedMethod();
	}

	public void setMethod(CalibrationMethod method) {
		chosenMethod = method;
		whenModified.notifySubscribers(this);
	}

	public boolean canBeSavedAsAlternative() {
		return preferences.useAltStd.get() && getMethod() != CalibrationMethod.BOAT;
	}

	public boolean isSavedAsAlternative() {
		return isSavedAsAlternative && canBeSavedAsAlternative();
	}

	public void setSavedAsAlternative(boolean isSavedAsAlternative) {
		this.isSavedAsAlternative = isSavedAsAlternative;
		whenModified.notifySubscribers(this);
	}

	public SigmaTarget getTarget() {
		return SigmaTarget.of(getMethod(), isSavedAsAlternative(), preferences);
	}

	public void goToChecklist() {
		// From here on, the method must not follow what is detected anymore
		chosenMethod = getMethod();
		isChecklistIgnored = false;
		setStep(Step.CHECKLIST);
	}

	// Checklist

	public List<CalibrationCheck> getChecks() {
		return createChecklist().check(getMethod());
	}

	public boolean hasFailedChecks() {
		return getChecks().stream().anyMatch(check -> check.level == Level.ERROR);
	}

	public boolean isChecklistIgnored() {
		return isChecklistIgnored;
	}

	public void setChecklistIgnored(boolean isChecklistIgnored) {
		this.isChecklistIgnored = isChecklistIgnored;
		whenModified.notifySubscribers(this);
	}

	public boolean canStartMeasuring() {
		return isChecklistIgnored || !hasFailedChecks();
	}

	public void goBackToMethod() {
		setStep(Step.METHOD);
	}

	public void startMeasuring() {
		if (!canStartMeasuring())
			return;
		stopMeasuring();
		choiceByThrowId.clear();
		isBiasCorrected = false;
		isUnusualSigmaConfirmed = false;
		try {
			startError = null;
			calibrator = calibratorFactory.createGuidedCalibrator(getMethod());
			calibratorSubscription = calibrator.whenModified().subscribe(__ -> whenModified.notifySubscribers(this));
		} catch (RuntimeException e) {
			Logger.log("Cannot start the calibration", e);
			startError = e.toString();
		}
		setStep(Step.MEASURE);
	}

	private void stopMeasuring() {
		if (calibrator == null)
			return;
		calibratorSubscription.dispose();
		calibrator.dispose();
		calibrator = null;
	}

	// Measure

	/**
	 * Why measuring cannot work, null if it does.
	 */
	public String getError() {
		return calibrator == null ? startError : calibrator.getTypingError();
	}

	public GameKey getOpenCommandKey() {
		return calibratorFactory.getOpenCommandKey();
	}

	public boolean isMeasuredWithPixelAdjustments() {
		return getMethod() == CalibrationMethod.ZOOMED || getMethod() == CalibrationMethod.BOAT && preferences.angleAdjustmentType.get() == AngleAdjustmentType.TALL;
	}

	public CalibratorSnapshot getMeasurements() {
		return calibrator == null ? CalibratorSnapshot.EMPTY : calibrator.createSnapshot();
	}

	public CalibrationAnalysis analyze(CalibratorSnapshot measurements) {
		List<Boolean> choices = new ArrayList<>();
		measurements.throwIds.forEach(id -> choices.add(choiceByThrowId.get(id)));
		return new CalibrationAnalysis(measurements.errors == null ? new double[0] : measurements.errors, choices, isBiasCorrected);
	}

	public void setThrowIncluded(int throwId, boolean isIncluded) {
		choiceByThrowId.put(throwId, isIncluded);
		whenModified.notifySubscribers(this);
	}

	public void removeThrow(int throwId) {
		if (calibrator != null)
			calibrator.removeThrow(throwId);
	}

	public void removeLastThrow() {
		List<Integer> throwIds = getMeasurements().throwIds;
		if (!throwIds.isEmpty())
			removeThrow(throwIds.get(throwIds.size() - 1));
	}

	public void goBackToChecklist() {
		stopMeasuring();
		setStep(Step.CHECKLIST);
	}

	public boolean canReview() {
		return analyze(getMeasurements()).estimate != null;
	}

	public void goToReview() {
		if (canReview())
			setStep(Step.REVIEW);
	}

	// Review

	public void goBackToMeasuring() {
		setStep(Step.MEASURE);
	}

	public boolean isBiasCorrected() {
		return isBiasCorrected;
	}

	public void setBiasCorrected(boolean isBiasCorrected) {
		this.isBiasCorrected = isBiasCorrected;
		whenModified.notifySubscribers(this);
	}

	public double getCrosshairCorrection() {
		return preferences.crosshairCorrection.get();
	}

	public boolean isUnusualSigmaConfirmed() {
		return isUnusualSigmaConfirmed;
	}

	public void setUnusualSigmaConfirmed(boolean isUnusualSigmaConfirmed) {
		this.isUnusualSigmaConfirmed = isUnusualSigmaConfirmed;
		whenModified.notifySubscribers(this);
	}

	public double getCurrentSigma() {
		return getTarget().preference(preferences).get();
	}

	/**
	 * The certainty of the example, now and after saving.
	 */
	public double[] getExampleCertainties(double newSigma) {
		String key = getMethod() + " " + getCurrentSigma() + " " + newSigma;
		if (!key.equals(cachedExampleKey)) {
			cachedExample = new double[] { CalibrationExample.getCertainty(getMethod(), getCurrentSigma(), preferences), CalibrationExample.getCertainty(getMethod(), newSigma, preferences) };
			cachedExampleKey = key;
		}
		return cachedExample;
	}

	public boolean canSave(CalibrationAnalysis analysis) {
		return analysis.estimate != null && analysis.numberOfThrowsNeeded() == 0 && (isUnusualSigmaConfirmed || getMethod().isUsual(analysis.estimate.sigma));
	}

	/**
	 * Returns whether it could be saved.
	 */
	public boolean save() {
		CalibrationAnalysis analysis = analyze(getMeasurements());
		if (!canSave(analysis))
			return false;
		double previousCorrection = getCrosshairCorrection();
		Double newCorrection = isBiasCorrected && analysis.bias != null ? analysis.getCorrectedCrosshair(previousCorrection) : null;
		CalibrationRecord record = new CalibrationRecord(System.currentTimeMillis() / 1000, getMethod(), getTarget(), analysis.estimate.sigma, getCurrentSigma(), analysis.numberOfAcceptedThrows(),
				newCorrection, newCorrection == null ? null : previousCorrection);
		getTarget().preference(preferences).set((float) analysis.estimate.sigma);
		if (newCorrection != null)
			preferences.crosshairCorrection.set(newCorrection);
		history.add(record);
		Logger.log("Calibrated " + record.target.id + " to " + record.sigma + " with " + record.numberOfThrows + " throws");
		return true;
	}

	@Override
	public void dispose() {
		stopMeasuring();
	}

}
