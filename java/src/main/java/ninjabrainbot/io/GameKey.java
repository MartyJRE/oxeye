package ninjabrainbot.io;

import java.awt.event.KeyEvent;

/**
 * A key as Minecraft names it in options.txt, that can be pressed with a Robot.
 */
public class GameKey {

	public static final GameKey K = new GameKey(KeyEvent.VK_K, "K");

	private static final String LETTERS_AND_DIGITS = "abcdefghijklmnopqrstuvwxyz0123456789";
	/** Name, key code and label. */
	private static final Object[][] OTHER_KEYS = {
			{ "minus", KeyEvent.VK_MINUS, "-" }, { "equal", KeyEvent.VK_EQUALS, "=" }, { "left.bracket", KeyEvent.VK_OPEN_BRACKET, "[" }, { "right.bracket", KeyEvent.VK_CLOSE_BRACKET, "]" },
			{ "semicolon", KeyEvent.VK_SEMICOLON, ";" }, { "apostrophe", KeyEvent.VK_QUOTE, "'" }, { "grave.accent", KeyEvent.VK_BACK_QUOTE, "`" }, { "backslash", KeyEvent.VK_BACK_SLASH, "\\" },
			{ "comma", KeyEvent.VK_COMMA, "," }, { "period", KeyEvent.VK_PERIOD, "." }, { "slash", KeyEvent.VK_SLASH, "/" },
	};
	/** The keys by scan code, which versions before 1.13 store. A space is a key that cannot be used. */
	private static final String KEYS_BY_SCAN_CODE = "  1234567890-=  qwertyuiop[]  asdfghjkl;'` \\zxcvbnm,./";

	public final int keyCode;
	public final String label;

	private GameKey(int keyCode, String label) {
		this.keyCode = keyCode;
		this.label = label;
	}

	/**
	 * Returns null if the key is not set, or not one that can be pressed.
	 */
	public static GameKey fromMinecraft(String binding) {
		if (binding.startsWith("key.keyboard."))
			return fromName(binding.substring("key.keyboard.".length()));
		try {
			int scanCode = Integer.parseInt(binding);
			return scanCode < 0 || scanCode >= KEYS_BY_SCAN_CODE.length() ? null : fromLabel(KEYS_BY_SCAN_CODE.charAt(scanCode));
		} catch (NumberFormatException e) {
			return null;
		}
	}

	private static GameKey fromName(String name) {
		if (name.length() == 1 && LETTERS_AND_DIGITS.contains(name))
			return fromLabel(name.charAt(0));
		for (Object[] key : OTHER_KEYS) {
			if (key[0].equals(name))
				return new GameKey((int) key[1], (String) key[2]);
		}
		return null;
	}

	private static GameKey fromLabel(char label) {
		if (LETTERS_AND_DIGITS.indexOf(label) != -1)
			// The key codes of letters and digits are their characters
			return new GameKey(Character.toUpperCase(label), String.valueOf(Character.toUpperCase(label)));
		for (Object[] key : OTHER_KEYS) {
			if (key[2].equals(String.valueOf(label)))
				return new GameKey((int) key[1], (String) key[2]);
		}
		return null;
	}

}
