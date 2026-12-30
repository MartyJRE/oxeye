package ninjabrainbot.gui.components.labels;

import java.awt.Color;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.Insets;

import javax.swing.SwingConstants;
import javax.swing.plaf.basic.BasicHTML;
import javax.swing.text.View;

import ninjabrainbot.gui.components.ThemedComponent;
import ninjabrainbot.gui.style.SizePreference;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.gui.style.theme.WrappedColor;

public class ThemedLabel extends FittedLabel implements ThemedComponent, ILabel {

	public final boolean bold;

	private Font themedFont;
	private boolean singleLine = false;
	private String measuredText;
	private Font measuredFont;
	private float measuredWidth;

	private WrappedColor bgCol;
	private WrappedColor fgCol;

	public ThemedLabel(StyleManager styleManager) {
		this(styleManager, "");
	}

	public ThemedLabel(StyleManager styleManager, boolean centered) {
		this(styleManager, "", false, centered);
	}

	public ThemedLabel(StyleManager styleManager, String text) {
		this(styleManager, text, false);
	}

	public ThemedLabel(StyleManager styleManager, String text, boolean bold) {
		this(styleManager, text, bold, false);
	}

	public ThemedLabel(StyleManager styleManager, String text, boolean bold, boolean centered) {
		super(text);
		styleManager.registerThemedComponent(this);
		this.bold = bold;
		setHorizontalAlignment(centered ? SwingConstants.CENTER : SwingConstants.LEFT);

		bgCol = styleManager.currentTheme.COLOR_NEUTRAL;
		fgCol = styleManager.currentTheme.TEXT_COLOR_NEUTRAL;
	}

	public void updateSize(StyleManager styleManager) {
		themedFont = styleManager.fontSize(getTextSize(styleManager.size), !bold);
		setFont(themedFont);
		fitSingleLine();
	}

	@Override
	public void updateColors() {
		Color bg = getBackgroundColor();
		if (bg != null)
			setBackground(bg);
		Color fg = getForegroundColor();
		if (fg != null)
			setForeground(fg);
	}

	@Override
	public Dimension getPreferredSize() {
		View html = (View) getClientProperty(BasicHTML.propertyKey);
		if (isPreferredSizeSet() || html == null)
			return super.getPreferredSize();

		// Swing does not know that the text wraps until it has been painted, and underestimates its width which makes the last word disappear
		Insets insets = getInsets();
		int width = (int) Math.ceil(getHtmlWidthWithoutWrapping() * 1.05) + 2;
		int availableWidth = getWidth() - insets.left - insets.right;
		// Slightly too narrow, so that text that just about fits gets another line rather than being cut off
		html.setSize(availableWidth > 0 ? Math.min(availableWidth, width) - 2 : width, 0);
		int height = (int) Math.ceil(html.getPreferredSpan(View.Y_AXIS));
		return new Dimension(width + insets.left + insets.right, height + insets.top + insets.bottom);
	}

	private float getHtmlWidthWithoutWrapping() {
		if (!getText().equals(measuredText) || !getFont().equals(measuredFont)) {
			measuredText = getText();
			measuredFont = getFont();
			// The width of the view that is painted is whatever it was last painted with
			measuredWidth = BasicHTML.createHTMLView(this, getText()).getPreferredSpan(View.X_AXIS);
		}
		return measuredWidth;
	}

	/**
	 * For html without space for more lines.
	 */
	public void setSingleLine(boolean singleLine) {
		this.singleLine = singleLine;
	}

	@Override
	public void setText(String text) {
		super.setText(text);
		fitSingleLine();
	}

	@Override
	public void setBounds(int x, int y, int width, int height) {
		boolean isWidthChanged = width != getWidth();
		super.setBounds(x, y, width, height);
		if (isWidthChanged && getClientProperty(BasicHTML.propertyKey) != null) {
			fitSingleLine();
			revalidate();
		}
	}

	private void fitSingleLine() {
		if (!singleLine || themedFont == null || getWidth() <= 0 || getClientProperty(BasicHTML.propertyKey) == null)
			return;
		setFont(themedFont);
		int neededWidth = getPreferredSize().width;
		if (neededWidth > getWidth())
			setFont(themedFont.deriveFont(themedFont.getSize2D() * Math.max(SMALLEST_SCALE, 0.98f * getWidth() / neededWidth)));
	}

	public int getTextSize(SizePreference p) {
		return p.TEXT_SIZE_MEDIUM;
	}

	public void setBackgroundColor(WrappedColor color) {
		bgCol = color;
	}

	public void setForegroundColor(WrappedColor color) {
		fgCol = color;
	}

	protected Color getBackgroundColor() {
		return bgCol.color();
	}

	protected Color getForegroundColor() {
		return fgCol.color();
	}

}
