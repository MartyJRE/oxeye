package ninjabrainbot.diagnostics;

/**
 * Debug reports are pasted in public places, so the home directory, which usually contains the player's real name, is left out.
 */
class Privacy {

	private static final String HOME = System.getProperty("user.home", "");

	static String redact(String text) {
		return redact(text, HOME);
	}

	static String redact(String text, String home) {
		if (text == null || home.length() < 4)
			return text;
		return text.replace(home, "~").replace(home.replace('\\', '/'), "~");
	}

}
