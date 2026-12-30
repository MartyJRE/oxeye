package ninjabrainbot.io.gameview;

/**
 * Whether the game window has a tall resolution, which is used to zoom in on ender eyes.
 */
public enum ViewClass {

	TALL, NORMAL, UNKNOWN;

	/** Four times the height of a 1080p display. */
	public static final double DEFAULT_MIN_TALL_HEIGHT = 4320;

	/**
	 * @param tallHeightSetting the height of the player's tall resolution according to the settings
	 */
	public static ViewClass of(Double height, Double displayHeight, double tallHeightSetting) {
		if (height == null || !(height >= 1))
			return UNKNOWN;
		if (tallHeightSetting >= 2000 && Math.abs(height - tallHeightSetting) < 0.5)
			return TALL;
		double minTallHeight = displayHeight != null && displayHeight >= 1 ? 4 * displayHeight : DEFAULT_MIN_TALL_HEIGHT;
		return height >= minTallHeight ? TALL : NORMAL;
	}

}
