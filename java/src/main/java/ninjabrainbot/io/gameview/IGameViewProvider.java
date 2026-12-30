package ninjabrainbot.io.gameview;

public interface IGameViewProvider {

	/**
	 * The latest reading, never blocks.
	 */
	GameView current();

	/**
	 * Height of the display in physical pixels, null if unknown.
	 */
	Double displayHeight();

}
