package ninjabrainbot.model.calibration;

import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.stream.Collectors;

import ninjabrainbot.integrationtests.IntegrationTestBuilder;
import ninjabrainbot.io.gameview.GameView;
import ninjabrainbot.io.preferences.enums.AngleAdjustmentType;
import ninjabrainbot.model.calibration.CalibrationWizard.Step;
import ninjabrainbot.model.datastate.calibrator.ICommandTyper;
import ninjabrainbot.model.datastate.calibrator.ThrowRejection;
import ninjabrainbot.model.datastate.common.DetailedPlayerPosition;
import ninjabrainbot.model.datastate.endereye.MCDimension;
import ninjabrainbot.util.FakeGameViewProvider;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

public class CalibrationWizardTests {

	private static final double STRONGHOLD_X = 92 * 16 + 8;
	private static final double STRONGHOLD_Z = -13 * 16 + 8;

	private final IntegrationTestBuilder builder = new IntegrationTestBuilder();
	private final FakeGameViewProvider gameViewProvider = new FakeGameViewProvider(new GameView(1440.0, true, 30.0, 0.5, "key.keyboard.slash"), 1440.0);
	private final List<String> typedCommands = new ArrayList<>();
	private CalibrationHistory history = new CalibrationHistory(null);
	private boolean isTypingFailing = false;

	private final ICommandTyper commandTyper = new ICommandTyper() {
		@Override
		public void pressEnter() {
		}

		@Override
		public void releaseC() {
		}

		@Override
		public void typeCommand(String command) {
			if (isTypingFailing)
				throw new IllegalStateException("cannot open system clipboard");
			typedCommands.add(command);
		}
	};

	private CalibrationWizard createWizard() {
		return builder.createCalibratorFactory(commandTyper, gameViewProvider, history).createCalibrationWizard();
	}

	private CalibrationWizard startMeasuring(CalibrationMethod method) {
		CalibrationWizard wizard = createWizard();
		wizard.setMethod(method);
		wizard.goToChecklist();
		wizard.setChecklistIgnored(true);
		wizard.startMeasuring();
		assertEquals(Step.MEASURE, wizard.getStep());
		press(0, 0, 0, -31);
		return wizard;
	}

	private void press(double x, double z, double angle, double verticalAngle) {
		builder.inputCalibrationPosition(new DetailedPlayerPosition(x, 251, z, angle, verticalAngle, MCDimension.OVERWORLD));
	}

	private void measure(double error) {
		measure(error, 0, -31.2);
	}

	private void measure(double error, double distanceMoved, double verticalAngle) {
		String[] teleport = typedCommands.stream().filter(command -> command.startsWith("tp")).reduce((first, second) -> second).orElseThrow(AssertionError::new).split(" ");
		double x = Double.parseDouble(teleport[2]);
		double z = Double.parseDouble(teleport[4]);
		double angle = -Math.toDegrees(Math.atan2(STRONGHOLD_X - x, STRONGHOLD_Z - z));
		press(x + distanceMoved, z, angle + error, verticalAngle);
	}

	private void measureMany(int count, double error) {
		for (int i = 0; i < count; i++)
			measure(i % 2 == 0 ? error : -error);
	}

	private ThrowRejection.Reason lastRejection(CalibrationWizard wizard) {
		ThrowRejection rejection = wizard.getMeasurements().lastRejection;
		return rejection == null ? null : rejection.reason;
	}

	@Test
	void zoomedCalibrationIsSavedForZoomedThrowsAndCanBeRestored(@TempDir Path directory) {
		history = new CalibrationHistory(directory.resolve("history.json").toFile());
		builder.preferences.angleAdjustmentType.set(AngleAdjustmentType.TALL);
		builder.preferences.sigmaZoomed.set(0.007f);
		float sigma = builder.preferences.sigma.get();

		CalibrationWizard wizard = createWizard();
		assertEquals(CalibrationMethod.ZOOMED, wizard.getMethod());
		wizard.goToChecklist();
		assertFalse(wizard.hasFailedChecks());
		wizard.startMeasuring();
		press(0, 0, 0, -31);
		measureMany(10, 0.01);
		assertFalse(wizard.save(), "Too few throws");
		measureMany(20, 0.01);
		wizard.goToReview();
		assertEquals(Step.REVIEW, wizard.getStep());
		assertTrue(wizard.save());
		wizard.dispose();

		assertEquals(0.01, builder.preferences.sigmaZoomed.get(), 0.001);
		assertEquals(sigma, builder.preferences.sigma.get());

		CalibrationHistory loadedHistory = new CalibrationHistory(directory.resolve("history.json").toFile());
		CalibrationRecord record = loadedHistory.getLast(SigmaTarget.of(CalibrationMethod.ZOOMED, false, builder.preferences));
		assertEquals(30, record.numberOfThrows);
		loadedHistory.restore(record, builder.preferences);
		assertEquals(0.007f, builder.preferences.sigmaZoomed.get());
	}

	@Test
	void wrongSettingsAreFoundBeforeMeasuring() {
		CalibrationWizard wizard = createWizard();
		wizard.setMethod(CalibrationMethod.ZOOMED);
		wizard.goToChecklist();
		assertTrue(wizard.hasFailedChecks(), "Adjustments of 0.01 are wrong for zoomed measuring");
		wizard.startMeasuring();
		assertEquals(Step.CHECKLIST, wizard.getStep());

		builder.preferences.angleAdjustmentType.set(AngleAdjustmentType.TALL);
		assertFalse(wizard.hasFailedChecks());
		builder.preferences.resolutionHeight.set(1080f);
		assertTrue(wizard.hasFailedChecks(), "The zoom height");
	}

	@Test
	void badThrowsAreRejectedWithTheReason() {
		CalibrationWizard wizard = startMeasuring(CalibrationMethod.NORMAL);
		measureMany(8, 0.03);
		assertEquals(8, wizard.getMeasurements().eyeThrows.size());
		assertNull(lastRejection(wizard));

		measure(0, 0.5, -31.2);
		assertEquals(ThrowRejection.Reason.MOVED, lastRejection(wizard));
		measure(0, 0, 20);
		assertEquals(ThrowRejection.Reason.LOOKED_BELOW_HORIZON, lastRejection(wizard));
		measure(10);
		assertEquals(ThrowRejection.Reason.IMPLAUSIBLE_ANGLE, lastRejection(wizard));
		gameViewProvider.gameView = new GameView(16384.0, true, 30.0, 0.5, null);
		measure(0);
		assertEquals(ThrowRejection.Reason.MEASURED_IN_TALL_WINDOW, lastRejection(wizard));
		assertEquals(8, wizard.getMeasurements().eyeThrows.size());

		gameViewProvider.gameView = GameView.UNKNOWN;
		measure(0.02);
		assertNull(lastRejection(wizard));
		assertEquals(9, wizard.getMeasurements().eyeThrows.size());
	}

	@Test
	void outliersAreLeftOutUnlessThePlayerKeepsThem() {
		CalibrationWizard wizard = startMeasuring(CalibrationMethod.NORMAL);
		measureMany(20, 0.03);
		measure(1.5);
		CalibrationAnalysis analysis = wizard.analyze(wizard.getMeasurements());
		assertEquals(1, analysis.numberOfOutliers());
		assertEquals(0.03, analysis.estimate.sigma, 0.005);

		wizard.setThrowIncluded(wizard.getMeasurements().throwIds.get(20), true);
		assertTrue(wizard.analyze(wizard.getMeasurements()).estimate.sigma > 0.1);
	}

	@Test
	void constantOffsetIsFixedWithTheCrosshairCorrection() {
		CalibrationWizard wizard = startMeasuring(CalibrationMethod.NORMAL);
		for (int i = 0; i < 40; i++)
			measure(0.05 + (i % 2 == 0 ? 0.03 : -0.03));
		CalibrationAnalysis analysis = wizard.analyze(wizard.getMeasurements());
		assertTrue(analysis.isBiasSignificant);
		wizard.setBiasCorrected(true);
		assertTrue(wizard.save());
		assertEquals(-0.05, builder.preferences.crosshairCorrection.get(), 0.002);
		assertEquals(0.03, builder.preferences.sigma.get(), 0.005);
	}

	@Test
	void removingAThrowTypesNothingAndKeepsTheOthers() {
		CalibrationWizard wizard = startMeasuring(CalibrationMethod.NORMAL);
		measureMany(5, 0.03);
		int typedBefore = typedCommands.size();
		wizard.removeLastThrow();
		assertEquals(4, wizard.getMeasurements().eyeThrows.size());
		assertEquals(typedBefore, typedCommands.size());

		builder.triggerHotkey(builder.preferences.hotkeyIncrement);
		assertTrue(wizard.getMeasurements().eyeThrows.stream().allMatch(t -> t.correction() == 0), "The throw before the removed one must not be adjusted");
		measure(0.03);
		builder.triggerHotkey(builder.preferences.hotkeyIncrement);
		assertEquals(Collections.singletonList(0.01), wizard.getMeasurements().eyeThrows.stream().map(t -> t.correction()).filter(c -> c != 0).collect(Collectors.toList()));
	}

	@Test
	void failureToTypeIsShownAndDoesNotStopTheCalibration() {
		CalibrationWizard wizard = startMeasuring(CalibrationMethod.NORMAL);
		measure(0.03);
		isTypingFailing = true;
		measure(-0.03);
		assertTrue(wizard.getError().contains("clipboard"));
		isTypingFailing = false;
		// The player was not teleported
		press(0, 0, 0, -31);
		assertNull(wizard.getError());
		measure(0.03);
		assertEquals(3, wizard.getMeasurements().eyeThrows.size());
	}

	@Test
	void nothingIsTypedAfterClosing() {
		CalibrationWizard wizard = startMeasuring(CalibrationMethod.NORMAL);
		wizard.dispose();
		int typedBefore = typedCommands.size();
		press(0.5, 0.5, 0, -31);
		assertEquals(typedBefore, typedCommands.size());
	}

}
