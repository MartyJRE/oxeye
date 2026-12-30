package ninjabrainbot.gui.calibration;

import java.awt.Dimension;
import java.awt.Graphics;

import ninjabrainbot.gui.components.panels.ThemedPanel;
import ninjabrainbot.gui.style.StyleManager;

class ProgressBar extends ThemedPanel {

	private double progress = 0;

	ProgressBar(StyleManager styleManager) {
		super(styleManager);
		setOpaque(true);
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
		super.paintComponent(g);
		g.setColor(getForeground());
		g.fillRect(0, 0, (int) (getWidth() * progress), getHeight());
	}

}
