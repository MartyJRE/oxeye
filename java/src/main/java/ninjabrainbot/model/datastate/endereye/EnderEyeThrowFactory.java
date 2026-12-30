package ninjabrainbot.model.datastate.endereye;

import ninjabrainbot.io.gameview.GameView;
import ninjabrainbot.io.gameview.IGameViewProvider;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.enums.AngleAdjustmentType;
import ninjabrainbot.model.datastate.common.IDetailedPlayerPosition;
import ninjabrainbot.model.datastate.common.ILimitedPlayerPosition;
import ninjabrainbot.model.datastate.highprecision.BoatEnderEyeThrow;
import ninjabrainbot.model.datastate.highprecision.IBoatDataState;
import ninjabrainbot.util.Assert;

public class EnderEyeThrowFactory implements IEnderEyeThrowFactory {

	private final NinjabrainBotPreferences preferences;
	private static final double MIN_TALL_HEIGHT = 2000;
	private static final double DEFAULT_DISPLAY_HEIGHT = 1080;

	private final IBoatDataState boatDataState;
	private final IGameViewProvider gameViewProvider;

	public EnderEyeThrowFactory(NinjabrainBotPreferences preferences, IBoatDataState boatDataState, IGameViewProvider gameViewProvider) {
		this.gameViewProvider = gameViewProvider;
		this.preferences = preferences;
		this.boatDataState = boatDataState;
	}

	@Override
	public IEnderEyeThrow createEnderEyeThrowFromDetailedPlayerPosition(IDetailedPlayerPosition detailedPlayerPosition) {
		Assert.isTrue(detailedPlayerPosition.isInOverworld());
		GameView gameView = preferences.autoDetectGameView.get() ? gameViewProvider.current() : GameView.UNKNOWN;

		boolean isBoatThrow = preferences.usePreciseAngle.get() && boatDataState.boatAngle().get() != null;
		if (isBoatThrow)
			return new BoatEnderEyeThrow(detailedPlayerPosition, preferences, boatDataState.boatAngle().get()).withGameView(gameView.height, gameView.fov);

		return new NormalEnderEyeThrow(detailedPlayerPosition, preferences.crosshairCorrection.get()).withGameView(gameView.height, gameView.fov).withZoomed(isMeasuredZoomed(gameView.height));
	}

	/**
	 * Tools like Toolscreen's EyeZoom do not change the game window, but the tall resolution adjustment only makes sense for zoomed measuring.
	 */
	private boolean isMeasuredZoomed(Double gameHeight) {
		return preferences.sigmaByView.get() && (preferences.angleAdjustmentType.get() == AngleAdjustmentType.TALL || isTall(gameHeight));
	}

	private boolean isTall(Double gameHeight) {
		if (gameHeight == null)
			return false;
		double tallHeight = preferences.resolutionHeight.get();
		if (tallHeight >= MIN_TALL_HEIGHT && Math.abs(gameHeight - tallHeight) < 0.5)
			return true;
		Double displayHeight = gameViewProvider.displayHeight();
		return gameHeight >= 4 * (displayHeight != null && displayHeight >= 1 ? displayHeight : DEFAULT_DISPLAY_HEIGHT);
	}

	@Override
	public IEnderEyeThrow createEnderEyeThrowFromLimitedPlayerPosition(ILimitedPlayerPosition playerPosition) {
		Assert.isTrue(playerPosition.isInOverworld());

		boolean isBoatThrow = preferences.usePreciseAngle.get() && boatDataState.boatAngle().get() != null;
		if (isBoatThrow)
			return new BoatEnderEyeThrow(playerPosition, preferences, boatDataState.boatAngle().get());

		return new ManualEnderEyeThrow(playerPosition, preferences.crosshairCorrection.get());
	}

}
