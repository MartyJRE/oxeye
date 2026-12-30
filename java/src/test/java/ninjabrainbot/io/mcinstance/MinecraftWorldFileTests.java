package ninjabrainbot.io.mcinstance;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.FileTime;
import java.time.Duration;
import java.time.Instant;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.DisabledOnOs;
import org.junit.jupiter.api.condition.OS;
import org.junit.jupiter.api.io.TempDir;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

public class MinecraftWorldFileTests {

	private static final String[] SPAWN_REGIONS = { "r.-1.-1.mca", "r.-1.0.mca", "r.0.-1.mca", "r.0.0.mca" };

	@TempDir
	Path minecraftDirectory;

	private MinecraftWorldFile createWorld(String layoutMarker, String endRegionDirectory, String... regionFiles) throws IOException {
		Path world = minecraftDirectory.resolve("saves").resolve("w");
		Files.createDirectories(world.resolve(layoutMarker));
		Files.createDirectories(world.resolve(endRegionDirectory));
		for (String regionFile : regionFiles)
			Files.createFile(world.resolve(endRegionDirectory).resolve(regionFile));
		return new MinecraftWorldFile(new MinecraftInstance(minecraftDirectory.toString()), "w");
	}

	private void modifyLater(String regionFile, Duration delay) throws IOException {
		Files.setLastModifiedTime(minecraftDirectory.resolve("saves").resolve("w").resolve(regionFile), FileTime.from(Instant.now().plus(delay)));
	}

	// Java does not report creation times on Linux
	@Test
	@DisabledOnOs(OS.LINUX)
	void pregeneratedEndIsNotEntered() throws IOException {
		assertFalse(createWorld("region", "DIM1/region", SPAWN_REGIONS).isEndRegionGeneratedByPlayer());
	}

	@Test
	@DisabledOnOs(OS.LINUX)
	void pregeneratedEndIsNotEnteredWithNewLayout() throws IOException {
		MinecraftWorldFile world = createWorld("dimensions/minecraft", "dimensions/minecraft/the_end/region", SPAWN_REGIONS);
		assertFalse(world.isEndRegionGeneratedByPlayer());
		modifyLater("dimensions/minecraft/the_end/region/r.0.0.mca", Duration.ofMinutes(4));
		assertTrue(world.isEndRegionGeneratedByPlayer());
	}

	@Test
	void regionsWrittenLongAfterWorldCreationMeanEntered() throws IOException {
		MinecraftWorldFile world = createWorld("region", "DIM1/region", "r.0.0.mca");
		modifyLater("DIM1/region/r.0.0.mca", Duration.ofMinutes(6));
		assertTrue(world.isEndRegionGeneratedByPlayer());
	}

	@Test
	void moreThanTheSpawnRegionsMeanEntered() throws IOException {
		assertTrue(createWorld("region", "DIM1/region", "r.-1.-1.mca", "r.-1.0.mca", "r.0.-1.mca", "r.0.0.mca", "r.1.0.mca").isEndRegionGeneratedByPlayer());
	}

	@Test
	void missingEndOrWorldIsNotEntered() throws IOException {
		assertFalse(createWorld("region", "region").isEndRegionGeneratedByPlayer());
		assertFalse(new MinecraftWorldFile(new MinecraftInstance(minecraftDirectory.toString()), null).isEndRegionGeneratedByPlayer());
	}

}
