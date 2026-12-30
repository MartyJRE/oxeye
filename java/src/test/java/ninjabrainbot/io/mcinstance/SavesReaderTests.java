package ninjabrainbot.io.mcinstance;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;

import ninjabrainbot.event.ObservableField;
import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.DisabledOnOs;
import org.junit.jupiter.api.condition.OS;
import org.junit.jupiter.api.io.TempDir;

public class SavesReaderTests {

	@Test
	void savesFolderCreatedAfterTheInstanceWasFoundIsWatched(@TempDir Path minecraftDirectory) throws IOException {
		ObservableField<MinecraftInstance> activeInstance = new ObservableField<>(null);
		SavesReader savesReader = new SavesReader(activeInstance);
		activeInstance.set(new MinecraftInstance(minecraftDirectory.toString()));
		savesReader.pollEvents();
		Assertions.assertFalse(savesReader.isWatchingSavesDirectory());

		Files.createDirectory(minecraftDirectory.resolve("saves"));
		savesReader.pollEvents();
		Assertions.assertTrue(savesReader.isWatchingSavesDirectory());
	}

	// macOS takes up to 10 seconds to notice
	@Test
	@DisabledOnOs(OS.MAC)
	void recreatedSavesFolderIsWatchedAgain(@TempDir Path minecraftDirectory) throws Exception {
		Path saves = Files.createDirectory(minecraftDirectory.resolve("saves"));
		ObservableField<MinecraftInstance> activeInstance = new ObservableField<>(null);
		SavesReader savesReader = new SavesReader(activeInstance);
		activeInstance.set(new MinecraftInstance(minecraftDirectory.toString()));
		Assertions.assertTrue(savesReader.isWatchingSavesDirectory());

		Files.delete(saves);
		for (int i = 0; i < 100 && savesReader.isWatchingSavesDirectory(); i++) {
			Thread.sleep(50);
			savesReader.pollEvents();
		}
		Assertions.assertFalse(savesReader.isWatchingSavesDirectory());
		Files.createDirectory(saves);
		savesReader.pollEvents();
		Assertions.assertTrue(savesReader.isWatchingSavesDirectory());
	}

}
