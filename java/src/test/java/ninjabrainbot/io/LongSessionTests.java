package ninjabrainbot.io;

import java.awt.datatransfer.Clipboard;
import java.awt.datatransfer.DataFlavor;
import java.awt.datatransfer.StringSelection;
import java.awt.datatransfer.UnsupportedFlavorException;
import java.io.IOException;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Random;
import java.util.concurrent.atomic.AtomicBoolean;

import ninjabrainbot.event.Subscription;
import ninjabrainbot.io.mcinstance.MinecraftInstance;
import ninjabrainbot.io.preferences.HotkeyPreference;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.UnsavedPreferences;
import ninjabrainbot.io.preferences.enums.DefaultBoatType;
import ninjabrainbot.model.ModelState;
import ninjabrainbot.model.datastate.endereye.CoordinateInputSource;
import ninjabrainbot.model.datastate.endereye.EnderEyeThrowFactory;
import ninjabrainbot.model.information.InformationMessageList;
import ninjabrainbot.model.information.MismeasureWarningProvider;
import ninjabrainbot.model.input.ActiveInstanceInputHandler;
import ninjabrainbot.model.input.F3ILocationInputHandler;
import ninjabrainbot.model.input.HotkeyInputHandler;
import ninjabrainbot.model.input.PlayerPositionInputHandler;
import ninjabrainbot.util.FakeGameViewProvider;
import ninjabrainbot.util.FakeMinecraftWorldFile;
import ninjabrainbot.util.Logger;
import ninjabrainbot.util.MockedInstanceProvider;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * Many runs in a row with random input and failures, after which F3+C and the hotkeys must still work.
 */
public class LongSessionTests {

	private static final int STEPS = 1500;

	private final NinjabrainBotPreferences preferences = new NinjabrainBotPreferences(new UnsavedPreferences());
	private final UnreliableClipboard clipboard = new UnreliableClipboard();
	private final MockedInstanceProvider instanceProvider = new MockedInstanceProvider();
	private long clipboardChanges = 0;
	private boolean hasChangeCount;

	@BeforeEach
	void disableLogging() {
		Logger.enabled = false;
	}

	@AfterEach
	void enableLogging() {
		Logger.enabled = true;
	}

	@ParameterizedTest
	@ValueSource(ints = { 1, 2, 3, 4 })
	void inputStillWorksAfterManyRuns(int seed) throws InterruptedException {
		Random random = new Random(seed);
		hasChangeCount = seed % 2 == 0;
		preferences.sigma.set(0.005f);
		preferences.usePreciseAngle.set(true);
		preferences.autoResetWhenChangingInstance.set(true);

		ModelState model = new ModelState(preferences);
		ClipboardReader clipboardReader = new ClipboardReader(preferences, clipboard, () -> hasChangeCount ? clipboardChanges : null);
		clipboardReader.minMillisBetweenSameText = 0;
		CoordinateInputSource inputSource = new CoordinateInputSource(clipboardReader);
		new PlayerPositionInputHandler(inputSource, model.dataState, model.actionExecutor, preferences, new EnderEyeThrowFactory(preferences, model.dataState.boatDataState(), new FakeGameViewProvider()));
		new F3ILocationInputHandler(inputSource, model.dataState, model.actionExecutor, preferences);
		new ActiveInstanceInputHandler(instanceProvider, model.domainModel, model.dataState, model.actionExecutor, preferences);
		new HotkeyInputHandler(preferences, model.domainModel, model.dataState, model.actionExecutor);
		new InformationMessageList().AddInformationMessageProvider(new MismeasureWarningProvider(model.dataState, model.environmentState, preferences));
		boolean[] shouldFail = new boolean[1];
		model.dataState.getThrowList().subscribe(__ -> {
			if (shouldFail[0])
				throw new IllegalStateException("Subscriber failed");
		});

		AtomicBoolean isDone = new AtomicBoolean(false);
		Thread windowThread = new Thread(() -> {
			while (!isDone.get()) {
				Subscription subscription = clipboardReader.clipboardText().subscribe(__ -> {
				});
				Thread.yield();
				subscription.dispose();
			}
		});
		windowThread.start();

		List<HotkeyPreference> hotkeys = Arrays.asList(preferences.hotkeyReset, preferences.hotkeyUndo, preferences.hotkeyRedo, preferences.hotkeyIncrement, preferences.hotkeyDecrement, preferences.hotkeyBoat, preferences.hotkeyMod360, preferences.hotkeyLock, preferences.hotkeyAltStd,
				preferences.hotkeyIgnoreLastThrow, preferences.hotkeyKeepLastThrow, preferences.hotkeyIncrementByN, preferences.hotkeyHalfDecrement);
		for (int i = 0; i < STEPS; i++) {
			shouldFail[0] = random.nextInt(50) == 0;
			clipboard.isFailing = random.nextInt(20) == 0;
			switch (random.nextInt(10)) {
				case 0:
				case 1:
				case 2:
				case 3:
				case 4:
					copyF3C(random.nextInt(8) == 0 ? "the_nether" : "overworld", random.nextDouble() * 3000 - 1500, random.nextDouble() * 3000 - 1500, random.nextDouble() * 360 - 180);
					break;
				case 5:
					copy("some other text " + random.nextInt());
					break;
				case 6:
				case 7:
					pressIgnoringFailures(hotkeys.get(random.nextInt(hotkeys.size())));
					break;
				case 8:
					try {
						instanceProvider.activeMinecraftWorld().set(new FakeMinecraftWorldFile(new MinecraftInstance("instance"), "world " + i, false));
					} catch (IllegalStateException ignored) {
					}
					break;
				case 9:
					preferences.defaultBoatType.set(DefaultBoatType.values()[random.nextInt(3)]);
					preferences.altClipboardReader.set(random.nextInt(4) == 0);
			}
			if (preferences.altClipboardReader.get() && random.nextInt(20) == 0)
				clipboardReader.forceRead();
			clipboardReader.poll();
		}
		isDone.set(true);
		windowThread.join();

		shouldFail[0] = false;
		clipboard.isFailing = false;
		preferences.altClipboardReader.set(false);
		preferences.defaultBoatType.set(DefaultBoatType.GRAY);
		if (model.dataState.locked().get())
			preferences.hotkeyLock.execute();
		for (int i = 0; i < 3; i++) {
			preferences.hotkeyReset.execute();
			Assertions.assertEquals(0, model.dataState.getThrowList().size());
			copyF3C("overworld", 1477.68, -211.29, -103.76);
			clipboardReader.poll();
			// Without a change count, the same text cannot be told apart from an old one
			Assertions.assertEquals(i == 0 || hasChangeCount ? 1 : 0, model.dataState.getThrowList().size());
		}
	}

	private static void pressIgnoringFailures(HotkeyPreference hotkey) {
		try {
			hotkey.execute();
		} catch (IllegalStateException ignored) {
		}
	}

	private void copyF3C(String dimension, double x, double z, double angle) {
		copy(String.format(Locale.US, "/execute in minecraft:%s run tp @s %.2f 70.00 %.2f %.2f -31.31", dimension, x, z, angle));
	}

	private void copy(String text) {
		clipboard.setContents(new StringSelection(text), null);
		clipboardChanges++;
	}

	private static class UnreliableClipboard extends Clipboard {

		boolean isFailing = false;

		UnreliableClipboard() {
			super("test");
		}

		@Override
		public Object getData(DataFlavor flavor) throws UnsupportedFlavorException, IOException {
			if (isFailing)
				throw new IllegalStateException("cannot open system clipboard");
			return super.getData(flavor);
		}
	}

}
