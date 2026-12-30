package ninjabrainbot.diagnostics;

import java.util.Arrays;
import java.util.regex.Pattern;
import java.util.stream.Collectors;

/**
 * Debug reports are pasted in public places, so the home directory, which usually contains the player's real name, is left out.
 */
class Privacy {

	private static final String HOME = System.getProperty("user.home", "");

	// Other spellings, such as short names on Windows
	private static final Pattern USER_DIRECTORY = Pattern.compile("(?i)([/\\\\](?:Users|home)[/\\\\])[^/\\\\\r\n]+(?=[/\\\\])");

	static String redact(String text) {
		return redact(text, HOME);
	}

	static String redact(String text, String home) {
		if (text == null)
			return null;
		if (home.length() >= 4) {
			// Windows paths can be written with other slashes and in another case. A longer name that starts the same is another directory.
			String anySlashes = Arrays.stream(home.split("[/\\\\]")).map(Pattern::quote).collect(Collectors.joining("[/\\\\]"));
			text = text.replaceAll("(?i)" + anySlashes + "(?=[/\\\\\"':,;)\r\n]|$)", "~");
		}
		return USER_DIRECTORY.matcher(text).replaceAll("$1<user>");
	}

}
