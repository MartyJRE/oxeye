package ninjabrainbot.model.datastate.calibrator;

import java.awt.AWTException;

import ninjabrainbot.io.GameKey;
import ninjabrainbot.io.KeyPresser;

public class RobotCommandTyper implements ICommandTyper {

	private static final int KEY_PRESS_DELAY = 150;

	private final KeyPresser keyPresser = new KeyPresser();
	private final GameKey openCommandKey;

	public RobotCommandTyper(GameKey openCommandKey) throws AWTException {
		this.openCommandKey = openCommandKey;
	}

	@Override
	public void pressEnter() throws InterruptedException {
		keyPresser.enter();
		Thread.sleep(60);
	}

	@Override
	public void releaseC() {
		keyPresser.releaseC();
	}

	@Override
	public void typeCommand(String command) throws InterruptedException {
		keyPresser.press(openCommandKey.keyCode);
		Thread.sleep(KEY_PRESS_DELAY);
		keyPresser.paste(command);
		keyPresser.enter();
		Thread.sleep(KEY_PRESS_DELAY);
	}

}
