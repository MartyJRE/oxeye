package ninjabrainbot.gui.options;

import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.GradientPaint;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.Shape;
import java.awt.geom.Line2D;
import java.awt.geom.Path2D;
import java.awt.geom.Rectangle2D;
import java.awt.geom.RoundRectangle2D;
import java.util.Arrays;

import ninjabrainbot.gui.components.labels.ThemedLabel;
import ninjabrainbot.gui.components.panels.ThemedPanel;
import ninjabrainbot.gui.style.SizePreference;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.gui.style.theme.WrappedColor;

public class Histogram extends ThemedPanel {

	private int[] counts;
	private int maxCount;
	private float min;
	private float max;
	private final int numBins;

	private static final int MIN_ERRORS_FOR_CURVE = 5;
	private static final double MAX_HEIGHT_PER_THROW = 40;
	private static final int TOP_GAP = 8;
	private static final int AXIS_GAP = 3;
	private static final int CORNER_SIZE = 6;

	private double standardDeviation = 0;

	private final ThemedLabel[] ticks = new ThemedLabel[3];
	Color histColor = Color.black;
	private int labelsHeight = 20;
	private int margin = 20;

	private final WrappedColor histCol;

	public Histogram(StyleManager styleManager, int numBins) {
		super(styleManager);
		this.numBins = numBins;
		counts = new int[numBins];
		maxCount = 0;
		for (int i = 0; i < ticks.length; i++) {
			ticks[i] = new ThemedLabel(styleManager, "") {
				@Override
				public int getTextSize(SizePreference p) {
					return p.TEXT_SIZE_SMALL;
				}
			};
			ticks[i].setForegroundColor(styleManager.currentTheme.TEXT_COLOR_WEAK);
			add(ticks[i]);
		}

		histCol = styleManager.currentTheme.COLOR_SATURATED;
	}

	private void updateBounds(double[] angleErrors) {
		max = 0.001F;
		for (double error : angleErrors) {
			double positiveError = Math.abs(error);
			if (positiveError == 0)
				continue;
			int digits = (int) Math.floor(Math.log10(positiveError));
			float roundedError = (float) (Math.ceil(positiveError / Math.pow(10, digits)) * Math.pow(10, digits));
			max = Math.max(max, roundedError);
		}
		min = -max;
	}

	private void updateTicks() {
		ticks[0].setText("" + min);
		ticks[1].setText("0");
		ticks[2].setText("" + max);
		revalidate();
	}

	@Override
	public void doLayout() {
		labelsHeight = 20;
		margin = 20;
		for (ThemedLabel tick : ticks) {
			tick.setSize(tick.getPreferredSize());
			labelsHeight = Math.max(labelsHeight, tick.getHeight());
			margin = Math.max(margin, (tick.getWidth() + 1) / 2);
		}
		for (int i = 0; i < ticks.length; i++)
			ticks[i].setLocation(margin + i * (getWidth() - 2 * margin) / 2 - ticks[i].getWidth() / 2, getHeight() - labelsHeight);
	}

	private void addData(float f) {
		float t = (f - min) / (max - min);
		int bin = (int) (t * numBins);
		if (bin < 0)
			bin = 0;
		if (bin >= numBins)
			bin = numBins - 1;
		counts[bin]++;
		if (counts[bin] > maxCount) {
			maxCount = counts[bin];
		}
	}

	@Override
	protected void paintComponent(Graphics graphics) {
		super.paintComponent(graphics);
		Graphics2D g = (Graphics2D) graphics.create();
		g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
		g.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL, RenderingHints.VALUE_STROKE_PURE);
		int baseline = getHeight() - labelsHeight - AXIS_GAP;
		int width = getWidth() - 2 * margin;

		drawGrid(g, baseline, width);
		// A few throws should not look like a lot
		double heightPerThrow = Math.min((baseline - TOP_GAP) / Math.max(maxCount, expectedMaxCount()), MAX_HEIGHT_PER_THROW);
		drawBars(g, baseline, width, heightPerThrow);
		if (standardDeviation > 0)
			drawExpectedDistribution(g, baseline, width, heightPerThrow);
		g.dispose();
	}

	private void drawGrid(Graphics2D g, int baseline, int width) {
		g.setColor(withAlpha(getForeground(), 60));
		g.draw(new Line2D.Double(margin, baseline, margin + width, baseline));
		g.setColor(withAlpha(getForeground(), 90));
		g.setStroke(new BasicStroke(1, BasicStroke.CAP_BUTT, BasicStroke.JOIN_MITER, 10, new float[] { 3, 4 }, 0));
		g.draw(new Line2D.Double(getWidth() / 2.0, TOP_GAP / 2.0, getWidth() / 2.0, baseline));
	}

	private void drawBars(Graphics2D g, int baseline, int width, double heightPerThrow) {
		double binWidth = (double) width / numBins;
		double gap = Math.min(4, binWidth / 5);
		g.setPaint(new GradientPaint(0, TOP_GAP, histColor, 0, baseline, withAlpha(histColor, 110)));
		Shape clip = g.getClip();
		// The lower corners are not rounded
		g.clip(new Rectangle2D.Double(0, 0, getWidth(), baseline));
		for (int i = 0; i < numBins; i++) {
			if (counts[i] == 0)
				continue;
			double height = counts[i] * heightPerThrow;
			g.fill(new RoundRectangle2D.Double(margin + i * binWidth + gap / 2, baseline - height, binWidth - gap, height + CORNER_SIZE, CORNER_SIZE, CORNER_SIZE));
		}
		g.setClip(clip);
	}

	/**
	 * The bell curve that the measured standard deviation stands for.
	 */
	private void drawExpectedDistribution(Graphics2D g, int baseline, int width, double heightPerThrow) {
		Path2D curve = new Path2D.Double();
		for (int i = 0; i <= width; i++) {
			double error = min + (max - min) * i / width;
			double y = baseline - expectedMaxCount() * Math.exp(-error * error / (2 * standardDeviation * standardDeviation)) * heightPerThrow;
			if (i == 0)
				curve.moveTo(margin, y);
			else
				curve.lineTo(margin + i, y);
		}
		g.setColor(withAlpha(getForeground(), 200));
		g.setStroke(new BasicStroke(1.6f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
		g.draw(curve);
	}

	private double expectedMaxCount() {
		if (standardDeviation == 0)
			return 0;
		int numberOfErrors = Arrays.stream(counts).sum();
		double binWidth = (max - min) / numBins;
		// No bin can have more than all of them, even if all errors are nearly the same
		return Math.min(numberOfErrors, numberOfErrors * binWidth / (standardDeviation * Math.sqrt(2 * Math.PI)));
	}

	private static Color withAlpha(Color color, int alpha) {
		return new Color(color.getRed(), color.getGreen(), color.getBlue(), alpha);
	}

	@Override
	public void updateColors() {
		super.updateColors();
		histColor = histCol.color();
	}

	public void setData(double[] angleErrors) {
		counts = new int[numBins];
		maxCount = 0;
		updateBounds(angleErrors);
		updateTicks();
		for (double d : angleErrors) {
			addData((float) d);
		}
		double squareSum = Arrays.stream(angleErrors).map(error -> error * error).sum();
		standardDeviation = angleErrors.length < MIN_ERRORS_FOR_CURVE ? 0 : Math.sqrt(squareSum / angleErrors.length);
		repaint();
	}

}
