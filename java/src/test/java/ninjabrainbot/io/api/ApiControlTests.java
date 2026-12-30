package ninjabrainbot.io.api;

import java.net.InetAddress;
import java.util.Arrays;
import java.util.Collections;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

public class ApiControlTests {

	@Test
	void everyActionHasAHotkey() {
		for (String action : new String[] { "reset", "undo", "redo", "increment", "decrement", "toggle-alt-std", "toggle-boat", "toggle-mod360", "toggle-lock", "ignore-last", "keep-last" })
			assertNotNull(ApiControl.getHotkeyNameOfAction(action), action);
		assertNull(ApiControl.getHotkeyNameOfAction("Reset"));
		assertNull(ApiControl.getHotkeyNameOfAction("minimize"));
	}

	@Test
	void inputKeysAreParsed() {
		assertEquals(3 + 1 + ApiControl.MAX_KEY_REPEATS, ApiControl.parseInputKeys("[[\"hotkey_increment\", 3], \"hotkey_reset\", [\"hotkey_undo\", 500]]").size());
		assertEquals(Collections.emptyList(), ApiControl.parseInputKeys("[]"));
		assertEquals(Collections.emptyList(), ApiControl.parseInputKeys(" [ [ \"hotkey_reset\" , 0 ] ] "));
		assertEquals(Arrays.asList("hotkey_increment_n", "hotkey_keep_last"), ApiControl.parseInputKeys("[\"hotkey_increment_n\",\n\"hotkey_keep_last\"]"));
		for (String invalid : new String[] { "", "{}", "[\"nope\"]", "[\"hotkey_minimize\"]", "[[\"hotkey_reset\"]]", "[[\"hotkey_reset\", -1]]", "[[\"hotkey_reset\", 1.0]]", "[[\"hotkey_reset\", 01]]",
				"[[\"hotkey_reset\", 4294967296]]", "[1]", "[hotkey_reset]", "['hotkey_reset']", "[\"hotkey_reset\",]", "[\"hotkey_reset\"] x", "[\"hotkey_reset\" \"hotkey_reset\"]" })
			assertNull(ApiControl.parseInputKeys(invalid), invalid);
	}

	@Test
	void longListOfKeysIsParsed() {
		String keys = String.join(",", Collections.nCopies(1100, "\"hotkey_undo\""));
		assertEquals(1100, ApiControl.parseInputKeys("[" + keys + "]").size());
		assertNull(ApiControl.parseInputKeys("[" + keys));
	}

	@Test
	void onlyLocalRequestsThatAreNotFromAWebPageAreAllowed() throws Exception {
		InetAddress local = InetAddress.getByName("127.0.0.1");
		InetAddress localV6 = InetAddress.getByName("::1");
		InetAddress mapped = InetAddress.getByName("::ffff:127.0.0.1");
		InetAddress lan = InetAddress.getByName("192.168.1.5");
		assertTrue(ApiControl.isLocalRequest(local, null, null, "localhost:52533"));
		assertTrue(ApiControl.isLocalRequest(localV6, null, null, "[::1]:52533"));
		assertTrue(ApiControl.isLocalRequest(mapped, null, null, "127.0.0.1:52533"));
		assertTrue(ApiControl.isLocalRequest(local, null, null, null));
		assertTrue(ApiControl.isLocalRequest(local, null, "none", null));
		assertFalse(ApiControl.isLocalRequest(lan, null, null, "localhost:52533"));
		assertFalse(ApiControl.isLocalRequest(null, null, null, "localhost:52533"));
		assertFalse(ApiControl.isLocalRequest(local, "https://evil.example", null, "localhost"));
		assertFalse(ApiControl.isLocalRequest(local, null, "cross-site", null));
		for (String host : new String[] { "evil.example:52533", "127.0.0.1.evil.example", "[evil.example]:52533", "192.168.1.5:52533", "127.0.0.1x", "" })
			assertFalse(ApiControl.isLocalRequest(local, null, null, host), host);
	}

}
