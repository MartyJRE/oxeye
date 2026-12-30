package ninjabrainbot.io.mcinstance.mac;

import java.awt.GraphicsConfiguration;
import java.awt.GraphicsDevice;
import java.awt.GraphicsEnvironment;
import java.awt.Rectangle;
import java.awt.geom.Rectangle2D;

import ninjabrainbot.io.gameview.WindowHeight;

class MacWindowSize {

	/**
	 * Returns null if the process has no window on screen.
	 */
	static WindowHeight readHeight(int processId) {
		Rectangle2D window = CoreGraphics.getLargestWindowBounds(processId);
		GraphicsConfiguration display = window == null || GraphicsEnvironment.isHeadless() ? null : getDisplayOf(window);
		if (display == null)
			return null;
		return WindowHeight.fromMacWindow(window.getHeight(), display.getBounds().getHeight(), display.getDefaultTransform().getScaleY());
	}

	private static GraphicsConfiguration getDisplayOf(Rectangle2D window) {
		GraphicsDevice[] devices = GraphicsEnvironment.getLocalGraphicsEnvironment().getScreenDevices();
		// The center of a tall borderless window can be outside of every display
		double[][] points = { { window.getCenterX(), window.getCenterY() }, { window.getX() + 1, window.getY() + 1 } };
		for (double[] point : points) {
			for (GraphicsDevice device : devices) {
				Rectangle bounds = device.getDefaultConfiguration().getBounds();
				if (bounds.contains(point[0], point[1]))
					return device.getDefaultConfiguration();
			}
		}
		return devices.length == 0 ? null : devices[0].getDefaultConfiguration();
	}

}
