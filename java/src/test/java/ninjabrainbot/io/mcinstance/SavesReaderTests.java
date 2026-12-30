package ninjabrainbot.io.mcinstance;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;

import ninjabrainbot.event.ObservableField;
import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.Test;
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

}
