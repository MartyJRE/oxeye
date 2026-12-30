package ninjabrainbot.gui.calibration;

import java.awt.Color;
import java.awt.Dimension;
import java.util.Locale;

import javax.swing.SwingConstants;
import javax.swing.border.EmptyBorder;

import ninjabrainbot.gui.buttons.FlatButton;
import ninjabrainbot.gui.components.labels.ThemedLabel;
import ninjabrainbot.gui.components.panels.ThemedPanel;
import ninjabrainbot.gui.style.SizePreference;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.model.calibration.CalibrationWizard;
import ninjabrainbot.model.calibration.ThrowStatus;
import ninjabrainbot.model.datastate.calibrator.CalibratorSnapshot;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.util.I18n;

/**
 * A measured throw, with buttons to leave it out or remove it.
 */
class CalibrationThrowRow extends ThemedPanel {

	/** Where each column starts, relative to the width. */
	private static final double[] COLUMNS = { 0, 0.07, 0.33, 0.48, 0.71, 0.86, 1 };

	private final Cell number;
	private final Cell angle;
	private final Cell error;
	private final Cell status;
	private final FlatButton includeButton;
	private final FlatButton removeButton;

	private int throwId;
	private boolean isIncluded;

	CalibrationThrowRow(StyleManager styleManager, CalibrationWizard wizard) {
		super(styleManager);
		setOpaque(false);
		setLayout(null);
		number = new Cell(styleManager);
		angle = new Cell(styleManager);
		error = new Cell(styleManager);
		status = new Cell(styleManager);
		includeButton = new RowButton(styleManager);
		includeButton.addActionListener(__ -> wizard.setThrowIncluded(throwId, !isIncluded));
		removeButton = new RowButton(styleManager);
		removeButton.setText(I18n.get("calibrator.redo"));
		removeButton.addActionListener(__ -> wizard.removeThrow(throwId));
		add(number);
		add(angle);
		add(error);
		add(status);
		add(includeButton);
		add(removeButton);
	}

	void showHeader() {
		number.show("#", null);
		angle.show(I18n.get("angle"), null);
		error.show(I18n.get("error"), null);
		status.show(I18n.get("calibrator.status"), null);
		includeButton.setVisible(false);
		removeButton.setVisible(false);
	}

	/**
	 * @param throwStatus null until the stronghold has been determined
	 */
	void showThrow(int index, CalibratorSnapshot measurements, ThrowStatus throwStatus) {
		IEnderEyeThrow eyeThrow = measurements.eyeThrows.get(index);
		throwId = measurements.throwIds.get(index);
		isIncluded = throwStatus != null && throwStatus.counts;
		Color color = throwStatus == ThrowStatus.OUTLIER || throwStatus == ThrowStatus.INCLUDED_OUTLIER ? CalibrationLabel.WARNING : null;
		String adjustments = eyeThrow.correctionIncrements() == 0 ? "" : String.format(Locale.US, " (%+d)", eyeThrow.correctionIncrements());
		number.show(String.valueOf(index + 1), color);
		angle.show(String.format(Locale.US, "%.3f", eyeThrow.horizontalAngle()) + adjustments, color);
		error.show(measurements.errors == null ? "-" : String.format(Locale.US, "%+.4f", measurements.errors[index]), color);
		status.show(throwStatus == null ? "" : I18n.get(throwStatus.textKey), color);
		includeButton.setVisible(throwStatus != null);
		includeButton.setText(I18n.get(isIncluded ? "calibrator.exclude" : "calibrator.include"));
	}

	@Override
	public void doLayout() {
		for (int i = 0; i < getComponentCount(); i++) {
			int x = (int) (COLUMNS[i] * getWidth());
			getComponent(i).setBounds(x, 0, (int) (COLUMNS[i + 1] * getWidth()) - x - 2, getHeight());
		}
	}

	@Override
	public void updateSize(StyleManager styleManager) {
		super.updateSize(styleManager);
		setPreferredSize(new Dimension(0, styleManager.size.TEXT_SIZE_SMALL + 3 * styleManager.size.PADDING_THIN));
	}

	private static class Cell extends ThemedLabel {

		private Color highlightColor;

		Cell(StyleManager styleManager) {
			super(styleManager);
			setHorizontalAlignment(SwingConstants.LEFT);
		}

		void show(String text, Color highlightColor) {
			setText(text);
			this.highlightColor = highlightColor;
			updateColors();
		}

		@Override
		protected Color getForegroundColor() {
			return highlightColor != null ? highlightColor : super.getForegroundColor();
		}

		@Override
		public int getTextSize(SizePreference p) {
			return p.TEXT_SIZE_SMALL;
		}
	}

	private static class RowButton extends FlatButton {

		RowButton(StyleManager styleManager) {
			super(styleManager, "");
			setBorder(new EmptyBorder(0, 0, 0, 0));
		}

		@Override
		public int getTextSize(SizePreference p) {
			return p.TEXT_SIZE_TINY;
		}
	}

}
