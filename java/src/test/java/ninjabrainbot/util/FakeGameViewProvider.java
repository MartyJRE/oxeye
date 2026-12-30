package ninjabrainbot.util;

import ninjabrainbot.io.gameview.GameView;
import ninjabrainbot.io.gameview.IGameViewProvider;

public class FakeGameViewProvider implements IGameViewProvider {

	public GameView gameView;
	public Double displayHeight;

	public FakeGameViewProvider() {
		this(GameView.UNKNOWN, null);
	}

	public FakeGameViewProvider(GameView gameView, Double displayHeight) {
		this.gameView = gameView;
		this.displayHeight = displayHeight;
	}

	@Override
	public GameView current() {
		return gameView;
	}

	@Override
	public Double displayHeight() {
		return displayHeight;
	}

}
