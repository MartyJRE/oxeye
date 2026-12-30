package ninjabrainbot.io.gameview;

import java.awt.GraphicsConfiguration;
import java.awt.GraphicsEnvironment;
import java.nio.file.Paths;

import ninjabrainbot.diagnostics.Heartbeat;
import ninjabrainbot.io.mcinstance.IActiveInstanceProvider;
import ninjabrainbot.io.mcinstance.MinecraftInstance;
import ninjabrainbot.io.preferences.BooleanPreference;
import ninjabrainbot.util.Logger;

/**
 * Reads the game view regularly on its own thread, since asking for the size of a window can be slow.
 */
public class SystemGameViewProvider implements IGameViewProvider, Runnable {

	private static final int INTERVAL_MILLIS = 500;

	private final IActiveInstanceProvider activeInstanceProvider;
	private final BooleanPreference isEnabled;

	private volatile GameView gameView = GameView.UNKNOWN;
	private volatile Double displayHeight = null;
	private boolean isFailing = false;

	public SystemGameViewProvider(IActiveInstanceProvider activeInstanceProvider, BooleanPreference isEnabled) {
		this.activeInstanceProvider = activeInstanceProvider;
		this.isEnabled = isEnabled;
	}

	public void start() {
		Thread thread = new Thread(this, "Game view reader");
		thread.setDaemon(true);
		thread.start();
	}

	@Override
	public GameView current() {
		// The reading can be from before the detection was switched off
		return isEnabled.get() ? gameView : GameView.UNKNOWN;
	}

	@Override
	public Double displayHeight() {
		return displayHeight;
	}

	@Override
	public void run() {
		while (true) {
			sample();
			try {
				Thread.sleep(INTERVAL_MILLIS);
			} catch (InterruptedException e) {
				return;
			}
		}
	}

	void sample() {
		Heartbeat.GAME_VIEW_POLL.beat();
		try {
			GameView newGameView = isEnabled.get() ? readGameView() : GameView.UNKNOWN;
			if (!newGameView.equals(gameView))
				Logger.debug(() -> "Game view: " + newGameView);
			gameView = newGameView;
			displayHeight = readDisplayHeight();
			isFailing = false;
		} catch (RuntimeException | LinkageError e) {
			gameView = GameView.UNKNOWN;
			if (!isFailing)
				Logger.log("Cannot read the game view", e);
			isFailing = true;
		}
	}

	private GameView readGameView() {
		MinecraftInstance instance = activeInstanceProvider.activeMinecraftInstance().get();
		if (instance == null)
			return GameView.UNKNOWN;
		return GameView.of(activeInstanceProvider.readGameWindowHeight(), MinecraftOptions.read(Paths.get(instance.minecraftDirectory, "options.txt")));
	}

	private static Double readDisplayHeight() {
		if (GraphicsEnvironment.isHeadless())
			return null;
		GraphicsConfiguration configuration = GraphicsEnvironment.getLocalGraphicsEnvironment().getDefaultScreenDevice().getDefaultConfiguration();
		return configuration.getBounds().height * configuration.getDefaultTransform().getScaleY();
	}

}
