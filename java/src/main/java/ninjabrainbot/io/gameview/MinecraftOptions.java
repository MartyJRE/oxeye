package ninjabrainbot.io.gameview;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;

/**
 * The contents of options.txt.
 */
class MinecraftOptions {

	private final Map<String, String> values = new HashMap<>();

	/**
	 * Returns null if the file cannot be read.
	 */
	static MinecraftOptions read(Path file) {
		try {
			return parse(new String(Files.readAllBytes(file), StandardCharsets.UTF_8));
		} catch (IOException e) {
			return null;
		}
	}

	static MinecraftOptions parse(String text) {
		MinecraftOptions options = new MinecraftOptions();
		for (String line : text.split("\\r?\\n")) {
			int separator = line.indexOf(':');
			if (separator != -1)
				options.values.put(line.substring(0, separator).trim(), line.substring(separator + 1).trim());
		}
		return options;
	}

	String get(String key) {
		return values.get(key);
	}

	Double getNumber(String key) {
		String value = get(key);
		if (value == null)
			return null;
		try {
			double number = Double.parseDouble(value);
			return Double.isFinite(number) ? number : null;
		} catch (NumberFormatException e) {
			return null;
		}
	}

	/**
	 * Minecraft stores the position of the slider, (fov - 70) / 40. Values that are too large for that are taken as degrees, the lowest FOV is 30.
	 */
	Double getFovInDegrees() {
		Double value = getNumber("fov");
		if (value == null)
			return null;
		return Math.abs(value) <= 1.5 ? 70 + 40 * value : value;
	}

}
