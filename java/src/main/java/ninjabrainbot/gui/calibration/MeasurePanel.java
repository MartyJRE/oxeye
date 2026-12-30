package ninjabrainbot.gui.calibration;

import java.awt.BorderLayout;
import java.awt.Container;
import java.awt.Dimension;
import java.awt.GridLayout;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

import javax.swing.JPanel;
import javax.swing.JScrollPane;
import javax.swing.SwingUtilities;
import javax.swing.border.EmptyBorder;

import ninjabrainbot.gui.buttons.FlatButton;
import ninjabrainbot.gui.components.layout.Divider;
import ninjabrainbot.gui.components.layout.StackPanel;
import ninjabrainbot.gui.frames.OptionsFrame;
import ninjabrainbot.gui.options.Histogram;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.model.calibration.CalibrationAnalysis;
import ninjabrainbot.model.calibration.CalibrationWizard;
import ninjabrainbot.model.datastate.calibrator.CalibratorSnapshot;
import ninjabrainbot.model.datastate.calibrator.ThrowRejection;
import ninjabrainbot.util.I18n;

public class MeasurePanel extends CalibrationPanel {

	/** Nobody walks this far between the teleport and the measurement by accident. */
	private static final double FAILED_TELEPORT_DISTANCE = 10;

	private final CalibrationLabel instruction;
	private final CalibrationLabel secondInstruction;
	private final CalibrationLabel error;
	private final CalibrationLabel rejection;
	private final JPanel throwRowsPanel;
	private final JScrollPane throwScrollPane;
	private final List<CalibrationThrowRow> throwRows = new ArrayList<>();
	private final Histogram histogram;
	private final ProgressBar progressBar;
	private final CalibrationLabel progress;
	private final CalibrationLabel currentSigma;
	private final CalibrationLabel outliers;
	private final FlatButton backButton;
	private final FlatButton undoButton;
	private final FlatButton reviewButton;

	public MeasurePanel(StyleManager styleManager, CalibrationWizard wizard, Runnable onCancel) {
		super(styleManager, wizard);
		JPanel instructions = new StackPanel();
		instructions.setOpaque(false);
		instruction = new CalibrationLabel(styleManager);
		secondInstruction = new CalibrationLabel(styleManager);
		error = new CalibrationLabel(styleManager);
		rejection = new CalibrationLabel(styleManager);
		instructions.add(instruction);
		instructions.add(secondInstruction);
		instructions.add(error);
		instructions.add(rejection);
		instructions.add(new Divider(styleManager));
		add(instructions, BorderLayout.NORTH);

		JPanel table = new JPanel(new BorderLayout());
		table.setOpaque(false);
		CalibrationThrowRow header = new CalibrationThrowRow(styleManager, wizard);
		header.showHeader();
		table.add(header, BorderLayout.NORTH);
		throwRowsPanel = createStack();
		throwScrollPane = createScrollPane(throwRowsPanel);
		table.add(throwScrollPane, BorderLayout.CENTER);

		histogram = new Histogram(styleManager, 15);
		progressBar = new ProgressBar(styleManager);
		progress = new CalibrationLabel(styleManager);
		currentSigma = new CalibrationLabel(styleManager);
		outliers = new CalibrationLabel(styleManager);
		JPanel statistics = new StackPanel();
		statistics.setOpaque(false);
		// Fonts for some languages are taller than their lines
		statistics.setBorder(new EmptyBorder(0, 0, OptionsFrame.PADDING, 0));
		statistics.add(progressBar);
		statistics.add(progress);
		statistics.add(currentSigma);
		statistics.add(outliers);
		JPanel right = new JPanel(new BorderLayout());
		right.setOpaque(false);
		right.add(histogram, BorderLayout.CENTER);
		right.add(statistics, BorderLayout.SOUTH);

		JPanel measurements = new JPanel(new TwoColumnLayout());
		measurements.setOpaque(false);
		measurements.add(table);
		measurements.add(right);
		add(measurements, BorderLayout.CENTER);

		addButton("calibrator.cancel", onCancel);
		backButton = addButton("calibrator.back", wizard::goBackToChecklist);
		undoButton = addButton("calibrator.undo_last", wizard::removeLastThrow);
		reviewButton = addButton("calibrator.review", wizard::goToReview);
	}

	@Override
	public void update() {
		CalibratorSnapshot measurements = wizard.getMeasurements();
		CalibrationAnalysis analysis = wizard.analyze(measurements);
		updateInstructions(measurements);
		updateThrows(measurements, analysis);

		histogram.setData(analysis.acceptedErrors);
		progressBar.setProgress((double) analysis.numberOfAcceptedThrows() / analysis.requiredThrows);
		String count = analysis.numberOfAcceptedThrows() + "/" + analysis.requiredThrows + ": ";
		if (analysis.numberOfThrowsNeeded() > 0)
			progress.show(count + I18n.get("calibrator.more_needed", analysis.numberOfThrowsNeeded()), null);
		else
			progress.show(count + I18n.get("calibrator.enough"), CalibrationLabel.GOOD);
		currentSigma.show(analysis.estimate == null ? null : I18n.get("calibrator.live_std", String.format(Locale.US, "%." + wizard.getMethod().decimals + "f", analysis.estimate.sigma)), null);
		outliers.show(analysis.numberOfOutliers() == 0 ? null : I18n.get("calibrator.outliers_left_out", analysis.numberOfOutliers()), CalibrationLabel.WARNING);

		backButton.setEnabled(measurements.eyeThrows.isEmpty());
		undoButton.setEnabled(!measurements.eyeThrows.isEmpty());
		reviewButton.setEnabled(analysis.estimate != null);
	}

	private void updateInstructions(CalibratorSnapshot measurements) {
		String throwInstruction = I18n.get(wizard.isMeasuredWithPixelAdjustments() ? "calibrator.throw_label_zoomed" : "calibrator.throw_label");
		if (!measurements.isReadyToCalibrate)
			instruction.show(I18n.get("calibrator.start_label"), null);
		else
			instruction.show(measurements.eyeThrows.isEmpty() ? throwInstruction : I18n.get("calibrator.measure_hint"), null);
		// Which way to adjust is easy to forget
		boolean isReminderShown = !measurements.eyeThrows.isEmpty() && wizard.isMeasuredWithPixelAdjustments();
		secondInstruction.show(isReminderShown ? throwInstruction : null, null);
		error.show(wizard.getError(), CalibrationLabel.BAD);
		rejection.show(measurements.lastRejection == null ? null : getText(measurements.lastRejection), CalibrationLabel.WARNING);
	}

	private String getText(ThrowRejection rejection) {
		switch (rejection.reason) {
			case MOVED:
				if (rejection.value > FAILED_TELEPORT_DISTANCE)
					return I18n.get("calibrator.rejected.not_teleported", String.format(Locale.US, "%.0f", rejection.value), wizard.getOpenCommandKey().label);
				return I18n.get("calibrator.rejected.moved", String.format(Locale.US, "%.2f", rejection.value));
			case LOOKED_BELOW_HORIZON:
				return I18n.get("calibrator.rejected.below_horizon", String.format(Locale.US, "%.1f", rejection.value));
			case IMPLAUSIBLE_ANGLE:
				return I18n.get("calibrator.rejected.implausible", String.format(Locale.US, "%+.2f", rejection.value));
			default:
				return I18n.get("calibrator.rejected.expected_normal", String.format(Locale.US, "%.0f", rejection.value));
		}
	}

	private void updateThrows(CalibratorSnapshot measurements, CalibrationAnalysis analysis) {
		int previousCount = (int) throwRows.stream().filter(CalibrationThrowRow::isVisible).count();
		int count = measurements.eyeThrows.size();
		while (throwRows.size() < count) {
			CalibrationThrowRow row = new CalibrationThrowRow(styleManager, wizard);
			throwRows.add(row);
			throwRowsPanel.add(row);
		}
		for (int i = 0; i < throwRows.size(); i++) {
			throwRows.get(i).setVisible(i < count);
			if (i < count)
				throwRows.get(i).showThrow(i, measurements, i < analysis.statuses.size() ? analysis.statuses.get(i) : null);
		}
		if (count > previousCount)
			SwingUtilities.invokeLater(() -> throwScrollPane.getVerticalScrollBar().setValue(throwScrollPane.getVerticalScrollBar().getMaximum()));
		throwRowsPanel.revalidate();
	}

	/**
	 * The table needs a bit more space than the histogram.
	 */
	private static class TwoColumnLayout extends GridLayout {

		@Override
		public void layoutContainer(Container parent) {
			int leftWidth = parent.getWidth() * 3 / 5 - OptionsFrame.PADDING;
			int rightX = leftWidth + 2 * OptionsFrame.PADDING;
			parent.getComponent(0).setBounds(0, 0, leftWidth, parent.getHeight());
			parent.getComponent(1).setBounds(rightX, 0, parent.getWidth() - rightX, parent.getHeight());
		}

		@Override
		public Dimension preferredLayoutSize(Container parent) {
			return new Dimension(0, 0);
		}
	}

}
