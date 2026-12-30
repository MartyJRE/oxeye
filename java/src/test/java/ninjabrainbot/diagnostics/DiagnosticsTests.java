package ninjabrainbot.diagnostics;

import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;

import ninjabrainbot.integrationtests.IntegrationTestBuilder;
import ninjabrainbot.io.gameview.GameView;
import ninjabrainbot.util.FakeGameViewProvider;
import ninjabrainbot.util.Logger;
import ninjabrainbot.util.MockedInstanceProvider;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

public class DiagnosticsTests {

	@Test
	void reportContainsWhatIsNeededAndNothingPrivate() {
		IntegrationTestBuilder builder = new IntegrationTestBuilder();
		Logger.setDebugMode(true);
		try {
			builder.setClipboard("/execute in minecraft:overworld run tp @s 1477.68 70.00 -211.29 -103.76 -31.31");
			builder.setClipboard("my secret password");
			Logger.log("Found " + System.getProperty("user.home") + File.separator + "instances");
			String report = new DebugReport(builder.preferences, builder.dataState, new MockedInstanceProvider(), new FakeGameViewProvider(new GameView(16384.0, true, 30.0, null, null), 1080.0)).create();
			assertTrue(report.contains("Eye throws: 1"), report);
			assertTrue(report.contains("run tp @s 1477.68"), report);
			assertTrue(report.contains("not from Minecraft (18 characters)"), report);
			assertTrue(report.contains("sigma = 0.1"), report);
			assertTrue(report.contains("Game view: height 16384.0, FOV 30.0"), report);
			assertTrue(report.contains("Clipboard checked: "), report);
			assertFalse(report.contains("Failed: "), report);
			assertFalse(report.contains("secret"), report);
			assertFalse(report.contains(System.getProperty("user.home")), report);
		} finally {
			Logger.setDebugMode(false);
		}
	}

	@Test
	void homeDirectoryIsRemovedWithBothKindsOfSlashes() {
		assertEquals("~\\a and ~/a and ~\\a", Privacy.redact("C:\\Users\\Jan\\a and C:/Users/Jan/a and c:\\users\\jan\\a", "C:\\Users\\Jan"));
		assertEquals("C:\\Users\\<user>\\a", Privacy.redact("C:\\Users\\JANNOV~1\\a", "C:\\Users\\Jan Novak"));
		assertEquals("C:\\Users\\<user>\\a", Privacy.redact("C:\\Users\\Jan Novak\\a", "C:\\Users\\Jan"));
	}

	@Test
	void largeLogFileIsReplaced(@TempDir Path directory) throws Exception {
		File file = directory.resolve("logs").resolve("test.log").toFile();
		LogFile logFile = new LogFile(file);
		StringBuilder longMessage = new StringBuilder();
		for (int i = 0; i < 100_000; i++)
			longMessage.append('x');
		for (int i = 0; i < 25; i++)
			logFile.append(longMessage + " " + i);
		assertTrue(new File(file.getPath() + ".old").exists());
		assertTrue(file.length() < 2 * 1024 * 1024);
		assertTrue(new String(Files.readAllBytes(file.toPath())).contains("x 24"));
		assertEquals(2, logFile.recentLines(2).size());
	}

}
