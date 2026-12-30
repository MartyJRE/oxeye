package ninjabrainbot.gui.calibration;

import java.awt.BorderLayout;
import java.awt.Color;
import java.util.Locale;

import javax.swing.JPanel;

import ninjabrainbot.gui.buttons.FlatButton;
import ninjabrainbot.gui.components.layout.Divider;
import ninjabrainbot.gui.style.SizePreference;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.model.calibration.CalibrationAnalysis;
import ninjabrainbot.model.calibration.CalibrationMethod;
import ninjabrainbot.model.calibration.CalibrationWizard;
import ninjabrainbot.util.I18n;

public class ReviewPanel extends CalibrationPanel {

	private final CalibrationLabel result;
	private final CalibrationLabel interval;
	private final CalibrationLabel robustEstimate;
	private final CalibrationLabel disagreement;
	private final CalibrationLabel bias;
	private final LabeledCheckbox correctBias;
	private final CalibrationLabel unusualSigma;
	private final LabeledCheckbox confirmUnusualSigma;
	private final CalibrationLabel beforeAndAfter;
	private final CalibrationLabel example;
	private final CalibrationLabel missingThrows;
	private final FlatButton saveButton;

	public ReviewPanel(StyleManager styleManager, CalibrationWizard wizard, Runnable onSaved) {
		super(styleManager, wizard);
		JPanel content = createStack();
		add(createScrollPane(content), BorderLayout.CENTER);

		result = new CalibrationLabel(styleManager) {
			@Override
			public int getTextSize(SizePreference p) {
				return p.TEXT_SIZE_MEDIUM;
			}
		};
		interval = new CalibrationLabel(styleManager);
		robustEstimate = new CalibrationLabel(styleManager);
		disagreement = new CalibrationLabel(styleManager);
		bias = new CalibrationLabel(styleManager);
		correctBias = new LabeledCheckbox(styleManager, wizard::setBiasCorrected);
		unusualSigma = new CalibrationLabel(styleManager);
		confirmUnusualSigma = new LabeledCheckbox(styleManager, wizard::setUnusualSigmaConfirmed);
		beforeAndAfter = new CalibrationLabel(styleManager);
		example = new CalibrationLabel(styleManager);
		missingThrows = new CalibrationLabel(styleManager);
		content.add(result);
		content.add(interval);
		content.add(robustEstimate);
		content.add(disagreement);
		content.add(new Divider(styleManager));
		content.add(bias);
		content.add(correctBias);
		content.add(unusualSigma);
		content.add(confirmUnusualSigma);
		content.add(new Divider(styleManager));
		content.add(beforeAndAfter);
		content.add(example);
		content.add(missingThrows);

		addButton("calibrator.back_to_measuring", wizard::goBackToMeasuring);
		saveButton = addButton("calibrator.save", () -> {
			if (wizard.save())
				onSaved.run();
		});
	}

	@Override
	public void update() {
		CalibrationAnalysis analysis = wizard.analyze(wizard.getMeasurements());
		saveButton.setEnabled(wizard.canSave(analysis));
		if (analysis.estimate == null)
			return;

		CalibrationMethod method = wizard.getMethod();
		result.show(I18n.get("calibrator.result", formatSigma(analysis.estimate.sigma)), null);
		interval.show(I18n.get("calibrator.result_interval", formatSigma(analysis.estimate.lower), formatSigma(analysis.estimate.upper), analysis.numberOfAcceptedThrows()) + ". " +
					  I18n.get(analysis.isBiasCorrected ? "calibrator.center_mean" : "calibrator.center_zero"), null);
		robustEstimate.show(I18n.get("calibrator.robust", formatSigma(analysis.robustSigma)), null);
		disagreement.show(analysis.doEstimatesDisagree ? I18n.get("calibrator.estimators_disagree") : null, CalibrationLabel.WARNING);
		updateBias(analysis);

		boolean isUnusual = !method.isUsual(analysis.estimate.sigma);
		unusualSigma.show(isUnusual ? I18n.get("calibrator.out_of_range", formatSigma(method.minUsualSigma), formatSigma(method.maxUsualSigma)) : null, CalibrationLabel.BAD);
		confirmUnusualSigma.setVisible(isUnusual);
		Color confirmationColor = wizard.isUnusualSigmaConfirmed() ? null : CalibrationLabel.WARNING;
		confirmUnusualSigma.show(I18n.get("calibrator.confirm_out_of_range"), confirmationColor, wizard.isUnusualSigmaConfirmed());

		double[] certainties = wizard.getExampleCertainties(analysis.estimate.sigma);
		beforeAndAfter.show(I18n.get("calibrator.before_after", MethodPanel.getName(wizard.getTarget().nameKey), formatSigma(wizard.getCurrentSigma()), formatSigma(analysis.estimate.sigma)), null);
		example.show(I18n.get("calibrator.example", method.exampleDistance, formatPercentage(certainties[0]), formatPercentage(certainties[1])), null);
		missingThrows.show(analysis.numberOfThrowsNeeded() == 0 ? null : I18n.get("calibrator.needs_more", analysis.numberOfThrowsNeeded()), CalibrationLabel.WARNING);
	}

	private void updateBias(CalibrationAnalysis analysis) {
		boolean isCorrectionOffered = analysis.bias != null && (analysis.isBiasSignificant || wizard.isBiasCorrected());
		correctBias.setVisible(isCorrectionOffered);
		if (analysis.bias == null) {
			bias.show(null, null);
			return;
		}
		String mean = String.format(Locale.US, "%+.4f", analysis.bias.mean);
		if (!isCorrectionOffered) {
			bias.show(I18n.get("calibrator.no_bias", mean), null);
			return;
		}
		bias.show(I18n.get("calibrator.bias_detected", mean, String.format(Locale.US, "%.4f", analysis.bias.pValue)), CalibrationLabel.WARNING);
		double correction = wizard.getCrosshairCorrection();
		correctBias.show(I18n.get("calibrator.bias_correct", String.format(Locale.US, "%.4f", correction), String.format(Locale.US, "%.4f", analysis.getCorrectedCrosshair(correction))), null, wizard.isBiasCorrected());
	}

	private String formatSigma(double sigma) {
		return String.format(Locale.US, "%." + wizard.getMethod().decimals + "f", sigma);
	}

	private static String formatPercentage(double probability) {
		return String.format(Locale.US, "%.1f", probability * 100);
	}

}
