package ninjabrainbot.model.datastate.calibrator;

/**
 * Types into Minecraft.
 */
public interface ICommandTyper {

	void pressEnter() throws InterruptedException;

	/**
	 * The player still holds C after F3+C, which would be typed as well.
	 */
	void releaseC();

	void typeCommand(String command) throws InterruptedException;

}
