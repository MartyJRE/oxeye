package ninjabrainbot.io.api;

import java.net.InetAddress;
import java.net.UnknownHostException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Consumer;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import ninjabrainbot.io.preferences.HotkeyPreference;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.util.Logger;

/**
 * Lets other programs on this computer press hotkeys and input F3+C text through the API, if the player has allowed it.
 */
class ApiControl {

	static final int MAX_KEY_REPEATS = 50;
	private static final int MAX_CLIPBOARD_CHARACTERS = 1000;

	private static final Map<String, String> HOTKEY_NAME_BY_ACTION = createHotkeyNameByAction();
	private static final Set<String> OTHER_HOTKEY_NAMES = new HashSet<>(Arrays.asList("hotkey_toggle_aa_mode", "hotkey_increment_n", "hotkey_decrement_n", "hotkey_half_increment", "hotkey_half_decrement"));

	// The names of hotkeys do not need escaping, so other strings do not have to be understood
	private static final String KEY_ENTRY = "\"(\\w+)\"|\\[\\s*\"(\\w+)\"\\s*,\\s*(0|[1-9]\\d{0,18})\\s*]";
	private static final Pattern KEY_ENTRY_PATTERN = Pattern.compile(KEY_ENTRY);
	private static final Pattern INPUT_KEYS_PATTERN = Pattern.compile("\\s*\\[\\s*(?:(?:" + KEY_ENTRY + ")\\s*(?:,\\s*(?:" + KEY_ENTRY + ")\\s*)*+)?]\\s*");

	private final NinjabrainBotPreferences preferences;
	private final Consumer<String> clipboardInput;

	ApiControl(NinjabrainBotPreferences preferences, Consumer<String> clipboardInput) {
		this.preferences = preferences;
		this.clipboardInput = clipboardInput;
	}

	private static Map<String, String> createHotkeyNameByAction() {
		Map<String, String> names = new HashMap<>();
		names.put("reset", "hotkey_reset");
		names.put("undo", "hotkey_undo");
		names.put("redo", "hotkey_redo");
		names.put("increment", "hotkey_increment");
		names.put("decrement", "hotkey_decrement");
		names.put("toggle-alt-std", "hotkey_alt_std");
		names.put("toggle-boat", "hotkey_boat");
		names.put("toggle-mod360", "hotkey_mod_360");
		names.put("toggle-lock", "hotkey_lock");
		names.put("ignore-last", "hotkey_toggle_ignore");
		names.put("keep-last", "hotkey_keep_last");
		return names;
	}

	boolean isAllowed() {
		return preferences.apiAllowControl.get();
	}

	/**
	 * Returns null if there is no such action.
	 */
	static String getHotkeyNameOfAction(String action) {
		return HOTKEY_NAME_BY_ACTION.get(action);
	}

	/**
	 * Parses a list of hotkey names, each optionally with how many times it is pressed, e.g. [["hotkey_increment", 3], "hotkey_reset"].
	 * Returns null if it is anything else.
	 */
	static List<String> parseInputKeys(String body) {
		if (!INPUT_KEYS_PATTERN.matcher(body).matches())
			return null;
		List<String> hotkeyNames = new ArrayList<>();
		Matcher matcher = KEY_ENTRY_PATTERN.matcher(body);
		while (matcher.find()) {
			String name = matcher.group(1) != null ? matcher.group(1) : matcher.group(2);
			if (!HOTKEY_NAME_BY_ACTION.containsValue(name) && !OTHER_HOTKEY_NAMES.contains(name))
				return null;
			long count = matcher.group(3) == null ? 1 : Long.parseLong(matcher.group(3));
			if (count > 0xFFFFFFFFL)
				return null;
			hotkeyNames.addAll(Collections.nCopies((int) Math.min(count, MAX_KEY_REPEATS), name));
		}
		return hotkeyNames;
	}

	void pressHotkeys(List<String> hotkeyNames) {
		for (String name : hotkeyNames) {
			try {
				HotkeyPreference hotkey = preferences.getHotkey(name);
				if (hotkey != null)
					hotkey.execute();
			} catch (RuntimeException e) {
				Logger.log("Hotkey " + name + " failed", e);
			}
		}
	}

	void inputClipboard(String text) {
		int length = text.codePointCount(0, text.length());
		if (length > MAX_CLIPBOARD_CHARACTERS)
			text = text.substring(0, text.offsetByCodePoints(0, MAX_CLIPBOARD_CHARACTERS));
		try {
			clipboardInput.accept(text);
		} catch (RuntimeException e) {
			Logger.log("Text from the API failed", e);
		}
	}

	/**
	 * Any web page can send requests to this computer. Browsers mark those with an origin or a fetch site, and a host that is not
	 * this computer means that the page has pointed its own domain here.
	 */
	static boolean isLocalRequest(InetAddress remoteAddress, String origin, String fetchSite, String host) {
		return remoteAddress != null && remoteAddress.isLoopbackAddress() && origin == null &&
			   (fetchSite == null || fetchSite.equalsIgnoreCase("none")) && (host == null || isLoopbackHost(host));
	}

	private static boolean isLoopbackHost(String host) {
		String name;
		if (host.startsWith("["))
			name = host.substring(1).split("]", 2)[0];
		else
			name = host.contains(":") ? host.substring(0, host.lastIndexOf(':')) : host;
		if (name.equalsIgnoreCase("localhost"))
			return true;
		// Only addresses, since looking up a name would ask the attacker
		if (!name.matches("127(\\.(0|[1-9]\\d{0,2})){3}|[0-9a-fA-F:]*:[0-9a-fA-F:]*"))
			return false;
		try {
			return InetAddress.getByName(name).isLoopbackAddress();
		} catch (UnknownHostException e) {
			return false;
		}
	}

}
