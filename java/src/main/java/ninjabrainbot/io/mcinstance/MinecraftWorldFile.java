package ninjabrainbot.io.mcinstance;

import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.Arrays;

public class MinecraftWorldFile implements IMinecraftWorldFile {

	private final MinecraftInstance minecraftInstance;
	// Name can be null if the name has not been found out yet
	private String name;
	private boolean hasEnteredEnd;

	private File endDimensionFile;

	private static final int MAX_PREGENERATED_END_REGIONS = 4;
	private static final long PREGENERATION_TIME_MILLIS = 2 * 60 * 1000;

	private static final String[] END_DIMENSION_REGION_NEW = {"dimensions", "minecraft", "the_end", "region"};
	private static final String[] END_DIMENSION_REGION_LEGACY = {"DIM1", "region"};
	private static final String[] LEGACY_LAYOUT_MARKER = {"region"};
	private static final String[] NEW_LAYOUT_MARKER = {"dimensions", "minecraft"};

	public MinecraftWorldFile(MinecraftInstance minecraftInstance, String name) {
		this.minecraftInstance = minecraftInstance;
		this.name = name;
		hasEnteredEnd = false;
	}

	@Override
	public MinecraftInstance minecraftInstance() {
		return minecraftInstance;
	}

	@Override
	public String name() {
		return name;
	}

	@Override
	public boolean hasEnteredEnd() {
		return hasEnteredEnd;
	}

	public void setName(String name) {
		this.name = name;
	}

	File getEndDimensionFile() {
		if (name == null)
			return null;

		if (worldPath(LEGACY_LAYOUT_MARKER).exists())
			endDimensionFile = worldPath(END_DIMENSION_REGION_LEGACY);

		if (worldPath(NEW_LAYOUT_MARKER).exists())
			endDimensionFile = worldPath(END_DIMENSION_REGION_NEW);

		if (endDimensionFile != null)
			return endDimensionFile;

		return null;
	}

	/**
	 * The End region folder existing is not enough, pre-generated worlds have the regions around the End spawn from the start.
	 */
	boolean isEndRegionGeneratedByPlayer() {
		File endRegionDirectory = getEndDimensionFile();
		if (endRegionDirectory == null || !endRegionDirectory.exists())
			return false;

		File[] regionFiles = endRegionDirectory.listFiles((__, fileName) -> fileName.endsWith(".mca"));
		if (regionFiles == null || regionFiles.length == 0 || regionFiles.length > MAX_PREGENERATED_END_REGIONS)
			return true;

		Long worldCreationTime = getWorldCreationTime();
		if (worldCreationTime == null)
			return true;
		return Arrays.stream(regionFiles).anyMatch(file -> file.lastModified() - worldCreationTime > PREGENERATION_TIME_MILLIS);
	}

	private Long getWorldCreationTime() {
		try {
			BasicFileAttributes attributes = Files.readAttributes(worldPath(new String[0]).toPath(), BasicFileAttributes.class);
			// Java returns the modification time where the creation time is not available
			if (attributes.creationTime().equals(attributes.lastModifiedTime()))
				return null;
			return attributes.creationTime().toMillis();
		} catch (IOException e) {
			return null;
		}
	}

	private File worldPath(String[] parts) {
		return Paths.get(minecraftInstance.savesDirectory).resolve(Paths.get(name, parts)).toFile();
	}

	void setHasEnteredEnd(boolean hasEnteredEnd) {
		this.hasEnteredEnd = hasEnteredEnd;
	}

	@Override
	public String toString() {
		return Paths.get(minecraftInstance.savesDirectory, name != null ? name : "").toString();
	}

}
