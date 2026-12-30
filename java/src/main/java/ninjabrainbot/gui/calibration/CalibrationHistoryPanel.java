package ninjabrainbot.gui.calibration;

import java.awt.BorderLayout;
import java.util.List;
import java.util.Locale;

import javax.swing.JPanel;

import ninjabrainbot.gui.buttons.FlatButton;
import ninjabrainbot.gui.frames.OptionsFrame;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.model.calibration.CalibrationRecord;
import ninjabrainbot.model.calibration.CalibrationWizard;
import ninjabrainbot.util.I18n;

public class CalibrationHistoryPanel extends CalibrationPanel {

	private final CalibrationLabel restored;

	public CalibrationHistoryPanel(StyleManager styleManager, CalibrationWizard wizard, Runnable onClosed) {
		super(styleManager, wizard);
		JPanel content = createStack();
		add(createScrollPane(content), BorderLayout.CENTER);

		content.add(new CalibrationLabel(styleManager, I18n.get("settings.calibration_history_explanation")));
		restored = new CalibrationLabel(styleManager);
		restored.show(null, null);
		content.add(restored);
		List<CalibrationRecord> records = wizard.getHistory().getRecords();
		for (int i = records.size() - 1; i >= 0; i--)
			content.add(createRow(records.get(i)));

		addButton("calibrator.back", onClosed);
	}

	private JPanel createRow(CalibrationRecord record) {
		JPanel row = new JPanel(new BorderLayout(OptionsFrame.PADDING, 0));
		row.setOpaque(false);
		String text = MethodPanel.getName(record.target.nameKey) + ". " +
					  I18n.get("settings.calibration_history_entry", record.getDate(), I18n.get("calibrator.method." + record.method.id), MethodPanel.formatSigma(record, record.sigma), MethodPanel.formatSigma(record, record.previousSigma));
		if (record.crosshairCorrection != null)
			text += I18n.get("settings.calibration_history_crosshair", String.format(Locale.US, "%.4f", record.crosshairCorrection), String.format(Locale.US, "%.4f", record.previousCrosshairCorrection));
		row.add(new CalibrationLabel(styleManager, text), BorderLayout.CENTER);
		FlatButton restoreButton = createButton("settings.restore", () -> {
			wizard.restore(record);
			restored.show(I18n.get("settings.calibration_restored", MethodPanel.getName(record.target.nameKey), MethodPanel.formatSigma(record, record.previousSigma)), CalibrationLabel.GOOD);
		});
		row.add(restoreButton, BorderLayout.EAST);
		return row;
	}

	@Override
	public void update() {
	}

}
