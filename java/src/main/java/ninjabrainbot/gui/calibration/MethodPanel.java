package ninjabrainbot.gui.calibration;

import java.awt.BorderLayout;
import java.util.EnumMap;
import java.util.Locale;
import java.util.Map;

import javax.swing.ButtonGroup;
import javax.swing.JPanel;
import javax.swing.border.EmptyBorder;

import ninjabrainbot.gui.components.layout.Divider;
import ninjabrainbot.gui.components.preferences.ThemedRadioButton;
import ninjabrainbot.gui.frames.OptionsFrame;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.model.calibration.CalibrationCheck;
import ninjabrainbot.model.calibration.CalibrationMethod;
import ninjabrainbot.model.calibration.CalibrationRecord;
import ninjabrainbot.model.calibration.CalibrationWizard;
import ninjabrainbot.util.I18n;

public class MethodPanel extends CalibrationPanel {

	private final CalibrationLabel suggestion;
	private final Map<CalibrationMethod, ThemedRadioButton> methodButtons = new EnumMap<>(CalibrationMethod.class);
	private final LabeledCheckbox saveAsAlternative;
	private final CalibrationLabel target;
	private final CalibrationLabel lastCalibration;

	public MethodPanel(StyleManager styleManager, CalibrationWizard wizard, Runnable onCancel, Runnable onHistoryOpened) {
		super(styleManager, wizard);
		JPanel content = createStack();
		add(createScrollPane(content), BorderLayout.CENTER);

		content.add(new CalibrationLabel(styleManager, I18n.get("calibrator.explanation")));
		content.add(new Divider(styleManager));
		suggestion = new CalibrationLabel(styleManager);
		content.add(suggestion);
		ButtonGroup buttonGroup = new ButtonGroup();
		for (CalibrationMethod method : CalibrationMethod.values()) {
			ThemedRadioButton button = new ThemedRadioButton(styleManager, I18n.get("calibrator.method." + method.id));
			button.addActionListener(__ -> wizard.setMethod(method));
			buttonGroup.add(button);
			methodButtons.put(method, button);
			content.add(button);
			CalibrationLabel explanation = new CalibrationLabel(styleManager, I18n.get("calibrator.method." + method.id + "_explanation"));
			explanation.setForegroundColor(styleManager.currentTheme.TEXT_COLOR_WEAK);
			explanation.setBorder(new EmptyBorder(0, 4 * OptionsFrame.PADDING, 0, 0));
			content.add(explanation);
		}
		content.add(new Divider(styleManager));
		saveAsAlternative = new LabeledCheckbox(styleManager, wizard::setSavedAsAlternative);
		content.add(saveAsAlternative);
		target = new CalibrationLabel(styleManager);
		content.add(target);
		lastCalibration = new CalibrationLabel(styleManager);
		lastCalibration.setForegroundColor(styleManager.currentTheme.TEXT_COLOR_WEAK);
		content.add(lastCalibration);

		addButton("calibrator.cancel", onCancel);
		addButton("calibrator.next", wizard::goToChecklist);
		if (!wizard.getHistory().getRecords().isEmpty())
			addButton("settings.calibration_history", onHistoryOpened);
	}

	@Override
	public void update() {
		CalibrationCheck reason = wizard.getReasonForSuggestion();
		suggestion.show(reason.getText(), reason.level == CalibrationCheck.Level.OK ? null : CalibrationLabel.WARNING);
		methodButtons.get(wizard.getMethod()).setSelected(true);
		saveAsAlternative.setVisible(wizard.canBeSavedAsAlternative());
		saveAsAlternative.show(I18n.get("calibrator.save_as_alternative"), null, wizard.isSavedAsAlternative());
		target.show(I18n.get("calibrator.target", getName(wizard.getTarget().nameKey)), null);
		CalibrationRecord record = wizard.getHistory().getLast(wizard.getTarget());
		lastCalibration.show(record == null ? null : I18n.get("settings.last_calibration", record.getDate(), I18n.get("calibrator.method." + record.method.id), formatSigma(record, record.sigma), record.numberOfThrows), null);
	}

	/**
	 * The name of a setting without the colon that some languages have.
	 */
	static String getName(String nameKey) {
		return I18n.get(nameKey).trim().replaceAll("[:：]$", "");
	}

	static String formatSigma(CalibrationRecord record, double sigma) {
		return String.format(Locale.US, "%." + record.method.decimals + "f", sigma);
	}

}
