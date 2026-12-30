package ninjabrainbot.gui.calibration;

import java.awt.Color;

import ninjabrainbot.gui.components.labels.ThemedLabel;
import ninjabrainbot.gui.style.SizePreference;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.model.calibration.CalibrationCheck;

/**
 * Text that wraps, and can be highlighted.
 */
class CalibrationLabel extends ThemedLabel {

	static final Color GOOD = new Color(0x7FB069);
	static final Color WARNING = new Color(0xD9A441);
	static final Color BAD = new Color(0xCC6E72);

	private Color highlightColor;

	CalibrationLabel(StyleManager styleManager) {
		super(styleManager);
	}

	CalibrationLabel(StyleManager styleManager, String text) {
		this(styleManager);
		show(text, null);
	}

	static Color getColor(CalibrationCheck.Level level) {
		switch (level) {
			case OK:
				return GOOD;
			case WARNING:
				return WARNING;
			default:
				return BAD;
		}
	}

	/**
	 * @param text the label is hidden if it is null
	 * @param highlightColor null for the usual color
	 */
	void show(String text, Color highlightColor) {
		setVisible(text != null);
		String html = text == null ? "" : "<html>" + text.replace("&", "&amp;").replace("<", "&lt;") + "</html>";
		if (!html.equals(getText()))
			setText(html);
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
