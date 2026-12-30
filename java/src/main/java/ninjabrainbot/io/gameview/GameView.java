package ninjabrainbot.io.gameview;

import java.util.Objects;

/**
 * What the game window and options.txt of the active Minecraft instance tell about how the player measures. Everything is null if unknown.
 */
public class GameView {

	public static final GameView UNKNOWN = new GameView(null, true, null, null, null);

	/** Height of the drawable area of the window in physical pixels. */
	public final Double height;
	/** False if the height is an estimate, macOS does not report the size without the title bar. */
	public final boolean isHeightExact;
	/** Vertical FOV in degrees. */
	public final Double fov;
	public final Double mouseSensitivity;
	/** The binding of "Open Command" as Minecraft stores it, e.g. key.keyboard.slash, or 53 before 1.13. */
	public final String openCommandKey;

	public GameView(Double height, boolean isHeightExact, Double fov, Double mouseSensitivity, String openCommandKey) {
		this.height = height;
		this.isHeightExact = isHeightExact;
		this.fov = fov;
		this.mouseSensitivity = mouseSensitivity;
		this.openCommandKey = openCommandKey;
	}

	static GameView of(WindowHeight windowHeight, MinecraftOptions options) {
		Double height = windowHeight != null && windowHeight.pixels >= 1 ? windowHeight.pixels : null;
		boolean isHeightExact = windowHeight == null || windowHeight.isExact;
		if (options == null)
			return new GameView(height, isHeightExact, null, null, null);
		Double fov = options.getFovInDegrees();
		if (fov != null && !(fov >= 1 && fov < 180))
			fov = null;
		return new GameView(height, isHeightExact, fov, options.getNumber("mouseSensitivity"), options.get("key_key.command"));
	}

	@Override
	public boolean equals(Object o) {
		if (!(o instanceof GameView))
			return false;
		GameView other = (GameView) o;
		return Objects.equals(height, other.height) && isHeightExact == other.isHeightExact && Objects.equals(fov, other.fov) &&
			   Objects.equals(mouseSensitivity, other.mouseSensitivity) && Objects.equals(openCommandKey, other.openCommandKey);
	}

	@Override
	public int hashCode() {
		return Objects.hash(height, isHeightExact, fov, mouseSensitivity, openCommandKey);
	}

	@Override
	public String toString() {
		return "height " + height + (isHeightExact ? "" : " (estimate)") + ", FOV " + fov + ", sensitivity " + mouseSensitivity + ", open command key " + openCommandKey;
	}

}
