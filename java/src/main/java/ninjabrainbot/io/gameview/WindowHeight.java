package ninjabrainbot.io.gameview;

/**
 * Height in physical pixels of the drawable area of a window.
 */
public class WindowHeight {

	private static final double MAC_TITLE_BAR_POINTS = 28;

	public final double pixels;
	public final boolean isExact;

	public WindowHeight(double pixels, boolean isExact) {
		this.pixels = pixels;
		this.isExact = isExact;
	}

	/**
	 * macOS only reports the size including the title bar, in points.
	 */
	public static WindowHeight fromMacWindow(double windowPoints, double displayPoints, double scale) {
		// A window with a title bar cannot be as tall as its display, so this is fullscreen or the borderless window of a resizing tool
		boolean hasNoTitleBar = windowPoints >= displayPoints - 1;
		double points = hasNoTitleBar ? windowPoints : Math.max(0, windowPoints - MAC_TITLE_BAR_POINTS);
		return new WindowHeight(Math.round(points * scale), hasNoTitleBar);
	}

}
