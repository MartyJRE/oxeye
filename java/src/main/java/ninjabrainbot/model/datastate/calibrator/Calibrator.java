package ninjabrainbot.model.datastate.calibrator;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Random;

import ninjabrainbot.event.DisposeHandler;
import ninjabrainbot.event.IDisposable;
import ninjabrainbot.event.IObservable;
import ninjabrainbot.event.IReadOnlyList;
import ninjabrainbot.event.ISubscribable;
import ninjabrainbot.event.ObservableField;
import ninjabrainbot.event.ObservableProperty;
import ninjabrainbot.io.gameview.GameView;
import ninjabrainbot.io.gameview.IGameViewProvider;
import ninjabrainbot.io.gameview.ViewClass;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.actions.endereye.ChangeLastAngleAction;
import ninjabrainbot.model.datastate.calculator.Calculator;
import ninjabrainbot.model.datastate.calculator.ICalculator;
import ninjabrainbot.model.datastate.calculator.ICalculatorResult;
import ninjabrainbot.model.datastate.common.DetachedDomainModel;
import ninjabrainbot.model.datastate.common.IDetailedPlayerPosition;
import ninjabrainbot.model.datastate.common.ILimitedPlayerPosition;
import ninjabrainbot.model.datastate.common.IPlayerPositionInputSource;
import ninjabrainbot.model.datastate.divine.DivineContext;
import ninjabrainbot.model.datastate.divine.IDivineContext;
import ninjabrainbot.model.datastate.endereye.EnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.ManualEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.NormalEnderEyeThrow;
import ninjabrainbot.model.datastate.highprecision.BoatEnderEyeThrow;
import ninjabrainbot.model.datastate.stronghold.Chunk;
import ninjabrainbot.model.domainmodel.IListComponent;
import ninjabrainbot.model.domainmodel.ListComponent;
import ninjabrainbot.model.environmentstate.CalculatorSettings;
import ninjabrainbot.model.environmentstate.StandardDeviationSettings;
import ninjabrainbot.util.I18n;
import ninjabrainbot.util.Logger;

public class Calibrator implements IDisposable {

	private final ICommandTyper commandTyper;

	private final ICalculator calculator;
	private final NinjabrainBotPreferences preferences;
	private final IObservable<Boolean> locked = new ObservableField<>(false);
	private final IListComponent<IEnderEyeThrow> throwList;
	private volatile boolean readyToCalibrate;
	private boolean readyToReadClipboard = false;
	private volatile boolean isDisposed = false;

	private final List<Integer> throwIds = new ArrayList<>();
	private int nextThrowId = 0;

	private Chunk stronghold;
	private double lastX;
	private double lastZ;

	private final IDivineContext divineContext = new DivineContext(new DetachedDomainModel());

	private final DisposeHandler disposeHandler = new DisposeHandler();
	private final ObservableProperty<Calibrator> whenModified = new ObservableProperty<>();

	private final boolean isBoatThrowCalibrator;
	private final boolean isManualCalibrator;
	private final ThrowValidation validation;
	private final IGameViewProvider gameViewProvider;
	private ThrowRejection lastRejection;
	private volatile String typingError;
	// An adjustment after a rejected or removed throw would change the one before it
	private boolean isLastInputLastThrow = false;

	/**
	 * @param validation null to only check that the player has not moved
	 */
	public Calibrator(CalculatorSettings calculatorSettings, IPlayerPositionInputSource playerPositionInputSource, NinjabrainBotPreferences preferences, boolean isBoatThrowCalibrator, boolean isManualCalibrator,
					  ICommandTyper commandTyper, IGameViewProvider gameViewProvider, ThrowValidation validation) {
		this.commandTyper = commandTyper;
		this.gameViewProvider = gameViewProvider;
		this.validation = validation;
		this.preferences = preferences;
		calculator = new Calculator(calculatorSettings, new StandardDeviationSettings(0.2, 0.2, 0.2, 0.2));
		throwList = new ListComponent<>("throw_list", new DetachedDomainModel(), 100);
		disposeHandler.add(playerPositionInputSource.whenNewLimitedPlayerPositionInputted().subscribe(this::onNewLimitedPlayerPositionInputted));
		disposeHandler.add(playerPositionInputSource.whenNewDetailedPlayerPositionInputted().subscribe(this::onNewDetailedPlayerPositionInputted));
		disposeHandler.add(preferences.hotkeyIncrement.whenTriggered().subscribe(__ -> changeLastAngle(1)));
		disposeHandler.add(preferences.hotkeyDecrement.whenTriggered().subscribe(__ -> changeLastAngle(-1)));
		disposeHandler.add(throwList.subscribe(__ -> whenModified.notifySubscribers(this)));
		readyToCalibrate = false;
		readyToReadClipboard = true;
		this.isBoatThrowCalibrator = isBoatThrowCalibrator;
		this.isManualCalibrator = isManualCalibrator;
	}

	private synchronized void changeLastAngle(int correctionIncrements) {
		if (isManualCalibrator || isLastInputLastThrow)
			new ChangeLastAngleAction(throwList, locked, preferences, correctionIncrements).execute();
	}

	/**
	 * Types nothing, since the click that removes a throw has left the game.
	 */
	public synchronized void removeThrow(int throwId) {
		int index = throwIds.indexOf(throwId);
		if (index == -1)
			return;
		isLastInputLastThrow = false;
		throwIds.remove(index);
		throwList.remove(throwList.get(index));
	}

	private void onNewLimitedPlayerPositionInputted(ILimitedPlayerPosition playerPosition) {
		if (!isManualCalibrator)
			return;
		try {
			ChangeLastAngleAction changeAngleAction = null;
			if (playerPosition.correctionIncrements() != 0)
				changeAngleAction = new ChangeLastAngleAction(throwList, locked, preferences, playerPosition.correctionIncrements());

			if (isBoatThrowCalibrator) {
				add(new BoatEnderEyeThrow(playerPosition, preferences, 0), changeAngleAction);
			} else {
				add(new ManualEnderEyeThrow(playerPosition, preferences.crosshairCorrection.get()), changeAngleAction);
			}
		} catch (InterruptedException e) {
			Thread.currentThread().interrupt();
		}
	}

	private void onNewDetailedPlayerPositionInputted(IDetailedPlayerPosition playerPosition) {
		if (isManualCalibrator)
			return;
		try {
			if (isBoatThrowCalibrator) {
				add(withGameView(new BoatEnderEyeThrow(playerPosition, preferences, 0)), null);
			} else {
				add(withGameView(new NormalEnderEyeThrow(playerPosition, preferences.crosshairCorrection.get())), null);
			}
		} catch (InterruptedException e) {
			Thread.currentThread().interrupt();
		}
	}

	/**
	 * Saved with the throw, so that adjustments are for the size of its pixels.
	 */
	private IEnderEyeThrow withGameView(EnderEyeThrow eyeThrow) {
		GameView gameView = gameViewProvider.current();
		return eyeThrow.withGameView(gameView.height, gameView.fov);
	}

	private void add(IEnderEyeThrow t, ChangeLastAngleAction changeAngleAction) throws InterruptedException {
		if (!readyToReadClipboard || isDisposed)
			return;

		// Typing takes seconds, the window must not wait for it
		List<String> commands = getCommandsAfterAdding(t, changeAngleAction);
		whenModified.notifySubscribers(this);
		type(commands);
	}

	private void type(List<String> commands) throws InterruptedException {
		if (commandTyper == null)
			return;
		try {
			typingError = null;
			if (isManualCalibrator)
				commandTyper.pressEnter();
			commandTyper.releaseC();
			for (String command : commands) {
				if (isDisposed)
					return;
				commandTyper.typeCommand(command);
			}
		} catch (RuntimeException e) {
			Logger.log("Failed to type into Minecraft", e);
			typingError = e.toString();
			whenModified.notifySubscribers(this);
		}
	}

	private synchronized List<String> getCommandsAfterAdding(IEnderEyeThrow t, ChangeLastAngleAction changeAngleAction) {
		List<String> commands = new ArrayList<>();
		lastRejection = null;
		isLastInputLastThrow = false;
		if (!readyToCalibrate) {
			commands.add("clear");
			commands.add("give @p minecraft:ender_eye");
			teleport(commands, 0.5, 0.5, 0, 0);
			readyToCalibrate = true;
			return commands;
		}

		lastRejection = validate(t);
		if (lastRejection != null) {
			commands.add("say " + I18n.get(lastRejection.reason.chatMessageKey));
			teleport(commands, lastX, lastZ, t.horizontalAngle(), -31.2);
			return commands;
		}

		if (throwList.size() >= throwList.maxCapacity())
			return commands;
		throwIds.add(nextThrowId++);
		throwList.add(t);
		isLastInputLastThrow = true;
		if (changeAngleAction != null)
			changeAngleAction.execute();

		Chunk closest;
		Chunk prediction;
		if (stronghold == null) {
			ICalculatorResult result = calculator.triangulate(throwList.get(), new ObservableField<>(t.getPlayerPosition()), divineContext);
			prediction = result.getBestPrediction().chunk;
			if (1.0 - prediction.weight < 1e-8) {
				stronghold = prediction;
			}
			closest = prediction;
		} else {
			closest = stronghold;
			prediction = stronghold;
		}
		double deltaX = closest.x * 16 + 8 - t.xInOverworld();
		double deltaZ = closest.z * 16 + 8 - t.zInOverworld();
		double phi = t.horizontalAngle() * Math.PI / 180.0;
		double perpendicularDistance = 100.0;
		double nextX = t.xInOverworld() + deltaX * 0.8 - Math.cos(phi) * perpendicularDistance;
		double nextZ = t.zInOverworld() + deltaZ * 0.8 - Math.sin(phi) * perpendicularDistance;
		// Face in the general direction of the stronghold
		Random random = new Random();
		double nextAlpha = getAlpha(prediction, nextX, nextZ) + (random.nextDouble() - 0.5) * 10.0;
		if (isBoatThrowCalibrator) {
			double sensitivity = isManualCalibrator ? preferences.sensitivityManual.get() : preferences.sensitivityAutomatic.get();
			double preMultiplier = sensitivity * (double) 0.6f + (double) 0.2f;
			preMultiplier = preMultiplier * preMultiplier * preMultiplier * 8.0D;
			double minInc = preMultiplier * 0.15D;
			nextAlpha = (float) (Math.round(nextAlpha / minInc) * minInc);
		}
		if (isManualCalibrator) {
			nextX = Math.floor(nextX) + 0.5;
			nextZ = Math.floor(nextZ) + 0.5;
		}
		teleport(commands, nextX, nextZ, nextAlpha, -31.2);
		return commands;
	}

	private ThrowRejection validate(IEnderEyeThrow t) {
		double distance = distanceFromIntendedPosition(t);
		if (distance > 0.05) // truncation error makes the distance non-zero
			return new ThrowRejection(ThrowRejection.Reason.MOVED, distance);
		if (validation == null)
			return null;

		if (t.verticalAngle() >= 0)
			return new ThrowRejection(ThrowRejection.Reason.LOOKED_BELOW_HORIZON, t.verticalAngle());
		if (validation.isMeasuredInNormalView && ViewClass.of(t.gameHeight(), gameViewProvider.displayHeight(), preferences.resolutionHeight.get()) == ViewClass.TALL)
			return new ThrowRejection(ThrowRejection.Reason.MEASURED_IN_TALL_WINDOW, t.gameHeight());
		if (stronghold != null) {
			double error = stronghold.getAngleError(preferences.mcVersion.get(), t);
			if (Math.abs(error) > validation.maxPlausibleError)
				return new ThrowRejection(ThrowRejection.Reason.IMPLAUSIBLE_ANGLE, error);
		}
		return null;
	}

	private double distanceFromIntendedPosition(IEnderEyeThrow t) {
		double dx = lastX - t.xInOverworld();
		double dz = lastZ - t.zInOverworld();
		return Math.sqrt(dx * dx + dz * dz);
	}

	private void teleport(List<String> commands, double x, double z, double alpha, double theta) {
		commands.add(String.format(Locale.US, "tp @p %.2f 128 %.2f %.5f %.2f", x, z, alpha, theta));
		commands.add(String.format(Locale.US, "setblock %d 250 %d minecraft:diamond_block", (int) Math.floor(x), (int) Math.floor(z)));
		commands.add(String.format(Locale.US, "tp @p %.2f 251 %.2f %.5f %.2f", x, z, alpha, theta));
		lastX = x;
		lastZ = z;
	}

	private double getAlpha(Chunk strongholdChunk, double x, double z) {
		double deltax = strongholdChunk.x * 16 + 8 - x;
		double deltaz = strongholdChunk.z * 16 + 8 - z;
		return -180 / Math.PI * Math.atan2(deltax, deltaz); // mod 360 necessary?
	}

	private double getSTD(McVersion version, Chunk result) {
		double[] errors = result.getAngleErrors(version, throwList.get());
		// Assume 0 mean
		double sqSum = 0;
		for (double e : errors) {
			sqSum += e * e;
		}
		// Unbiased (approximately, otherwise requires the gamma function)
		// If it is not assumed that the mean is 0, replace 0.5 with 1.5
		return Math.sqrt(sqSum / (errors.length - 0.5));
	}

	public synchronized boolean isStrongholdDetermined() {
		return stronghold != null;
	}

	public synchronized CalibratorSnapshot createSnapshot() {
		List<IEnderEyeThrow> eyeThrows = new ArrayList<>();
		throwList.forEach(eyeThrows::add);
		return new CalibratorSnapshot(readyToCalibrate, eyeThrows, new ArrayList<>(throwIds), getErrors(preferences.mcVersion.get()), lastRejection);
	}

	/**
	 * Null if typing into Minecraft works, or has not been tried yet.
	 */
	public String getTypingError() {
		return typingError;
	}

	public synchronized double getSTD(McVersion version) {
		if (stronghold == null)
			return -1;
		return getSTD(version, stronghold);
	}

	public synchronized double[] getErrors(McVersion version) {
		if (stronghold == null)
			return null;
		return stronghold.getAngleErrors(version, throwList.get());
	}

	public synchronized IReadOnlyList<IEnderEyeThrow> getThrows() {
		return throwList.getAsImmutable();
	}

	public boolean isReadyToCalibrate() {
		return readyToCalibrate;
	}

	public synchronized int getNumThrows() {
		return throwList.get().size();
	}

	public ISubscribable<Calibrator> whenModified() {
		return whenModified;
	}

	@Override
	public void dispose() {
		isDisposed = true;
		disposeHandler.dispose();
	}

}
