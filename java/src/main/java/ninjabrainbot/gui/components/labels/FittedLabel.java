package ninjabrainbot.gui.components.labels;

import java.awt.Font;
import java.awt.Graphics;
import java.awt.Insets;

import javax.swing.JLabel;

/**
 * Translations can be longer than the space for them. Slightly smaller text is better than text that is cut off.
 */
public class FittedLabel extends JLabel {

	static final float SMALLEST_SCALE = 0.55f;

	public FittedLabel(String text) {
		super(text);
	}

	public FittedLabel(String text, int horizontalAlignment) {
		super(text, horizontalAlignment);
	}

	@Override
	protected Graphics getComponentGraphics(Graphics g) {
		Graphics graphics = super.getComponentGraphics(g);
		graphics.setFont(getFittedFont());
		return graphics;
	}

	public Font getFittedFont() {
		Font font = getFont();
		String text = getText();
		if (font == null || text == null || text.isEmpty() || text.startsWith("<html>"))
			return font;
		Insets insets = getInsets();
		int availableWidth = getWidth() - insets.left - insets.right;
		int neededWidth = getFontMetrics(font).stringWidth(text);
		if (availableWidth <= 0 || neededWidth <= availableWidth)
			return font;
		float smallestSize = font.getSize2D() * SMALLEST_SCALE;
		Font fittedFont = font.deriveFont(Math.max(smallestSize, font.getSize2D() * availableWidth / neededWidth));
		// Text does not scale exactly linearly
		while (getFontMetrics(fittedFont).stringWidth(text) > availableWidth && fittedFont.getSize2D() > smallestSize)
			fittedFont = fittedFont.deriveFont(fittedFont.getSize2D() - 0.25f);
		return fittedFont;
	}

}
