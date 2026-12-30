package ninjabrainbot.gui.calibration;

import java.awt.BorderLayout;
import java.util.ArrayList;
import java.util.List;

import javax.swing.JPanel;

import ninjabrainbot.gui.buttons.FlatButton;
import ninjabrainbot.gui.components.layout.Divider;
import ninjabrainbot.gui.frames.OptionsFrame;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.model.calibration.CalibrationCheck;
import ninjabrainbot.model.calibration.CalibrationWizard;
import ninjabrainbot.util.I18n;

public class ChecklistPanel extends CalibrationPanel {

	private static final int MAX_CHECKS = 8;

	private final List<CheckRow> rows = new ArrayList<>();
	private final LabeledCheckbox ignoreChecklist;
	private final FlatButton startButton;

	public ChecklistPanel(StyleManager styleManager, CalibrationWizard wizard) {
		super(styleManager, wizard);
		JPanel content = createStack();
		add(createScrollPane(content), BorderLayout.CENTER);

		content.add(new CalibrationLabel(styleManager, I18n.get("calibrator.checklist_explanation")));
		content.add(new Divider(styleManager));
		for (int i = 0; i < MAX_CHECKS; i++) {
			CheckRow row = new CheckRow(styleManager);
			rows.add(row);
			content.add(row);
		}
		ignoreChecklist = new LabeledCheckbox(styleManager, wizard::setChecklistIgnored);
		content.add(ignoreChecklist);
		content.add(new Divider(styleManager));
		content.add(new CalibrationLabel(styleManager, I18n.get("calibrator.start_label")));

		addButton("calibrator.back", wizard::goBackToMethod);
		startButton = addButton("calibrator.start_measuring", wizard::startMeasuring);
	}

	@Override
	public void update() {
		List<CalibrationCheck> checks = wizard.getChecks();
		for (int i = 0; i < rows.size(); i++)
			rows.get(i).show(i < checks.size() ? checks.get(i) : null);
		ignoreChecklist.setVisible(wizard.hasFailedChecks());
		ignoreChecklist.show(I18n.get("calibrator.override_checklist"), CalibrationLabel.BAD, wizard.isChecklistIgnored());
		startButton.setEnabled(wizard.canStartMeasuring());
	}

	private static class CheckRow extends JPanel {

		private final CalibrationLabel mark;
		private final CalibrationLabel text;

		CheckRow(StyleManager styleManager) {
			super(new BorderLayout(OptionsFrame.PADDING, 0));
			setOpaque(false);
			mark = new CalibrationLabel(styleManager);
			text = new CalibrationLabel(styleManager);
			add(mark, BorderLayout.WEST);
			add(text, BorderLayout.CENTER);
		}

		void show(CalibrationCheck check) {
			setVisible(check != null);
			if (check == null)
				return;
			mark.show(check.level == CalibrationCheck.Level.OK ? "OK" : check.level == CalibrationCheck.Level.WARNING ? "!" : "X", CalibrationLabel.getColor(check.level));
			text.show(check.getText(), null);
		}
	}

}
