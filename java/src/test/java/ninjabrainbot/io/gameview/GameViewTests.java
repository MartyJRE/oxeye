package ninjabrainbot.io.gameview;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

import ninjabrainbot.io.mcinstance.MinecraftInstance;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.UnsavedPreferences;
import ninjabrainbot.util.MockedInstanceProvider;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

public class GameViewTests {

	private final NinjabrainBotPreferences preferences = new NinjabrainBotPreferences(new UnsavedPreferences());
	private final FakeWindow instanceProvider = new FakeWindow();
	private final SystemGameViewProvider gameViewProvider = new SystemGameViewProvider(instanceProvider, preferences.autoDetectGameView);

	private static class FakeWindow extends MockedInstanceProvider {
		WindowHeight height = new WindowHeight(16384, true);
		RuntimeException error;
		int reads = 0;

		@Override
		public WindowHeight readGameWindowHeight() {
			reads++;
			if (error != null)
				throw error;
			return height;
		}
	}

	private void setInstance(Path minecraftDirectory, String options) throws IOException {
		Files.write(minecraftDirectory.resolve("options.txt"), options.getBytes(StandardCharsets.UTF_8));
		instanceProvider.currentInstance.set(new MinecraftInstance(minecraftDirectory.toString()));
	}

	@Test
	void windowAndOptionsAreRead(@TempDir Path minecraftDirectory) throws IOException {
		gameViewProvider.sample();
		assertEquals(GameView.UNKNOWN, gameViewProvider.current());

		setInstance(minecraftDirectory, "fov:-1.0\nmouseSensitivity:0.02\nkey_key.command:key.keyboard.k\n");
		gameViewProvider.sample();
		assertEquals(new GameView(16384.0, true, 30.0, 0.02, "key.keyboard.k"), gameViewProvider.current());

		instanceProvider.height = null;
		Files.delete(minecraftDirectory.resolve("options.txt"));
		gameViewProvider.sample();
		assertEquals(GameView.UNKNOWN, gameViewProvider.current());
	}

	@Test
	void unusableValuesAreUnknown() {
		GameView gameView = GameView.of(new WindowHeight(0, true), MinecraftOptions.parse("fov:200"));
		assertNull(gameView.height);
		assertNull(gameView.fov);
	}

	@Test
	void nothingIsReadWhenDetectionIsOff(@TempDir Path minecraftDirectory) throws IOException {
		setInstance(minecraftDirectory, "fov:0.0");
		gameViewProvider.sample();
		assertEquals(1, instanceProvider.reads);

		preferences.autoDetectGameView.set(false);
		assertEquals(GameView.UNKNOWN, gameViewProvider.current());
		gameViewProvider.sample();
		assertEquals(1, instanceProvider.reads);
		preferences.autoDetectGameView.set(true);
		assertEquals(GameView.UNKNOWN, gameViewProvider.current(), "The old reading is gone");
	}

	@Test
	void readingContinuesAfterAnError(@TempDir Path minecraftDirectory) throws IOException {
		setInstance(minecraftDirectory, "fov:0.0");
		instanceProvider.error = new IllegalStateException("The window cannot be read");
		gameViewProvider.sample();
		assertEquals(GameView.UNKNOWN, gameViewProvider.current());
		instanceProvider.error = null;
		gameViewProvider.sample();
		assertEquals(70, gameViewProvider.current().fov);
	}

	@Test
	void heightOfMacWindows() {
		// A 748 points tall window on a display with scale 2: without the title bar, then doubled
		WindowHeight withTitleBar = WindowHeight.fromMacWindow(748, 982, 2);
		assertEquals(1440, withTitleBar.pixels);
		assertFalse(withTitleBar.isExact);
		assertEquals(474, WindowHeight.fromMacWindow(502, 1080, 1).pixels);
		WindowHeight fullscreen = WindowHeight.fromMacWindow(982, 982, 2);
		assertEquals(1964, fullscreen.pixels);
		assertTrue(fullscreen.isExact);
		assertEquals(32768, WindowHeight.fromMacWindow(16384, 982, 2).pixels, "A borderless window taller than the display");
	}

}
