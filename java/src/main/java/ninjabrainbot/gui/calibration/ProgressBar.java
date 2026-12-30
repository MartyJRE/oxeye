package ninjabrainbot.gui.calibration;

import java.awt.Dimension;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.RenderingHints;

import ninjabrainbot.gui.components.panels.ThemedPanel;
import ninjabrainbot.gui.style.StyleManager;

class ProgressBar extends ThemedPanel {

	private double progress = 0;

	ProgressBar(StyleManager styleManager) {
		super(styleManager);
		setOpaque(false);
		setBackgroundColor(styleManager.currentTheme.COLOR_SLIGHTLY_STRONG);
		setForegroundColor(styleManager.currentTheme.COLOR_SATURATED);
	}

	void setProgress(double progress) {
		this.progress = Math.min(1, progress);
		repaint();
	}

	@Override
	public void updateSize(StyleManager styleManager) {
		super.updateSize(styleManager);
		setPreferredSize(new Dimension(0, styleManager.size.PADDING));
	}

	@Override
	protected void paintComponent(Graphics g) {
		Graphics2D graphics = (Graphics2D) g.create();
		graphics.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
		graphics.setColor(getBackground());
		graphics.fillRoundRect(0, 0, getWidth(), getHeight(), getHeight(), getHeight());
		graphics.setColor(getForeground());
		if (progress > 0)
			graphics.fillRoundRect(0, 0, Math.max(getHeight(), (int) (getWidth() * progress)), getHeight(), getHeight(), getHeight());
		graphics.dispose();
	}

}
