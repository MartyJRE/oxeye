package ninjabrainbot.io.api;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.ConnectException;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

import ninjabrainbot.io.preferences.HotkeyPreference;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.UnsavedPreferences;
import ninjabrainbot.model.ModelState;
import ninjabrainbot.model.information.InformationMessageList;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

public class ApiControlHttpTests {

	private static final String F3C = "/execute in minecraft:overworld run tp @s 1 2 3 4 5";

	private final List<String> received = Collections.synchronizedList(new ArrayList<>());
	private NinjabrainBotPreferences preferences;
	private NinjabrainBotHttpServer httpServer;
	private int port;

	@BeforeEach
	void startServer() throws IOException {
		preferences = new NinjabrainBotPreferences(new UnsavedPreferences());
		port = getFreePort();
		preferences.httpPort.set(port);
		preferences.enableHttpServer.set(true);
		for (HotkeyPreference hotkey : new HotkeyPreference[] { preferences.hotkeyReset, preferences.hotkeyUndo, preferences.hotkeyRedo, preferences.hotkeyIncrement, preferences.hotkeyDecrement, preferences.hotkeyAltStd,
				preferences.hotkeyBoat, preferences.hotkeyMod360, preferences.hotkeyLock, preferences.hotkeyIgnoreLastThrow })
			hotkey.whenTriggered().subscribe(h -> received.add(h.getName()));
		ModelState model = new ModelState(preferences);
		httpServer = new NinjabrainBotHttpServer(model.dataState, model.domainModel, new InformationMessageList(), preferences, received::add);
	}

	@AfterEach
	void stopServer() {
		httpServer.dispose();
	}

	private static int getFreePort() throws IOException {
		while (true) {
			try (ServerSocket serverSocket = new ServerSocket(0)) {
				if (serverSocket.getLocalPort() >= 1024)
					return serverSocket.getLocalPort();
			}
		}
	}

	private String send(int port, String method, String path, String body, String... headers) throws IOException {
		StringBuilder request = new StringBuilder(method + " " + path + " HTTP/1.1\r\nConnection: close\r\nContent-Length: " + body.getBytes(StandardCharsets.UTF_8).length + "\r\n");
		if (!String.join("", headers).contains("Host:"))
			request.append("Host: localhost\r\n");
		for (String header : headers)
			request.append(header).append("\r\n");
		try (Socket socket = new Socket(InetAddress.getByName("127.0.0.1"), port)) {
			socket.setSoTimeout(10000);
			socket.getOutputStream().write((request + "\r\n" + body).getBytes(StandardCharsets.UTF_8));
			ByteArrayOutputStream response = new ByteArrayOutputStream();
			InputStream inputStream = socket.getInputStream();
			for (int b = inputStream.read(); b != -1; b = inputStream.read())
				response.write(b);
			return new String(response.toByteArray(), StandardCharsets.UTF_8);
		}
	}

	private void assertResponse(int status, String text, String method, String path, String body, String... headers) throws IOException {
		String response = send(port, method, path, body, headers);
		assertTrue(response.startsWith("HTTP/1.1 " + status + " "), method + " " + path + ": " + response);
		if (text != null)
			assertTrue(response.endsWith("\r\n\r\n" + text), response);
	}

	@Test
	void controlIsOffByDefault() throws IOException {
		assertResponse(403, "API control is switched off in the settings", "POST", "/api/v1/action/reset", "");
		assertResponse(403, null, "POST", "/api/v1/input-keys", "[\"hotkey_reset\"]");
		assertResponse(403, null, "POST", "/api/v1/input-clipboard", "1 2 3");
		assertResponse(200, null, "GET", "/api/v1/ping", "");
		assertTrue(received.isEmpty());
	}

	@Test
	void actionsPressHotkeys() throws IOException {
		preferences.apiAllowControl.set(true);
		String[][] actions = { { "reset", "hotkey_reset" }, { "undo", "hotkey_undo" }, { "redo", "hotkey_redo" }, { "increment", "hotkey_increment" }, { "decrement", "hotkey_decrement" }, { "toggle-alt-std", "hotkey_alt_std" },
				{ "toggle-boat", "hotkey_boat" }, { "toggle-mod360", "hotkey_mod_360" }, { "toggle-lock", "hotkey_lock" }, { "ignore-last", "hotkey_toggle_ignore" } };
		List<String> expected = new ArrayList<>();
		for (String[] action : actions) {
			assertResponse(200, "success", "POST", "/api/v1/action/" + action[0], "");
			expected.add(action[1]);
		}
		assertResponse(400, "", "POST", "/api/v1/action/explode", "");
		assertResponse(400, "", "POST", "/api/v1/action", "");
		assertEquals(expected, received);

		preferences.apiAllowControl.set(false);
		assertResponse(403, null, "POST", "/api/v1/action/reset", "");
		assertEquals(expected, received);
	}

	@Test
	void otherMethodsThanPostAreRefused() throws IOException {
		for (boolean isAllowed : new boolean[] { true, false }) {
			preferences.apiAllowControl.set(isAllowed);
			for (String[] request : new String[][] { { "GET", "action/reset" }, { "GET", "action/keep-last" }, { "DELETE", "action/reset" }, { "PUT", "action/undo" }, { "HEAD", "action/undo" }, { "GET", "input-keys" }, { "GET", "input-clipboard" } }) {
				String response = send(port, request[0], "/api/v1/" + request[1], "");
				assertTrue(response.startsWith("HTTP/1.1 405 "), response);
				assertTrue(response.contains("Allow: POST\r\n"), response);
			}
		}
		assertTrue(received.isEmpty());
	}

	@Test
	void requestsFromWebPagesAreRefused() throws IOException {
		preferences.apiAllowControl.set(true);
		for (String header : new String[] { "Origin: https://evil.example", "Sec-Fetch-Site: cross-site", "Host: evil.example:52533" })
			assertResponse(403, "API control only accepts requests made on this computer", "POST", "/api/v1/action/reset", "", header);
		assertTrue(received.isEmpty());
		assertResponse(200, "success", "POST", "/api/v1/action/reset", "", "Host: 127.0.0.1:52533");
	}

	@Test
	void inputKeysAndClipboard() throws IOException {
		preferences.apiAllowControl.set(true);
		assertResponse(200, "success", "POST", "/api/v1/input-keys", "[[\"hotkey_increment\", 3], \"hotkey_reset\"]");
		assertResponse(400, "Invalid request body", "POST", "/api/v1/input-keys", "[\"hotkey_nope\"]");
		assertResponse(200, "copied", "POST", "/api/v1/input-clipboard", F3C);
		List<String> expected = new ArrayList<>(Collections.nCopies(3, "hotkey_increment"));
		expected.add("hotkey_reset");
		expected.add(F3C);
		assertEquals(expected, received);
	}

	@Test
	void largeInputIsLimited() throws IOException {
		preferences.apiAllowControl.set(true);
		assertResponse(200, "copied", "POST", "/api/v1/input-clipboard", String.join("", Collections.nCopies(1500, "\u00e1")));
		assertEquals(1000, received.get(0).length());
		assertResponse(400, "Unreadable or too large request body", "POST", "/api/v1/input-clipboard", String.join("", Collections.nCopies(16 * 1024 + 1, "a")));
		assertEquals(1, received.size());
	}

	@Test
	void changingThePortOrAddressRestartsTheServer() throws IOException {
		int oldPort = port;
		port = getFreePort();
		preferences.httpPort.set(port);
		assertResponse(200, null, "GET", "/api/v1/ping", "");
		assertThrows(ConnectException.class, () -> send(oldPort, "GET", "/api/v1/ping", ""));

		preferences.apiLocalOnly.set(true);
		assertResponse(200, null, "GET", "/api/v1/ping", "");
		assertNull(httpServer.error().get());
	}

	@Test
	void takenPortIsReportedUntilAnotherOneIsChosen() throws IOException {
		try (ServerSocket taken = new ServerSocket(0)) {
			preferences.httpPort.set(taken.getLocalPort());
			assertNotNull(httpServer.error().get());
			assertTrue(httpServer.error().get().contains("" + taken.getLocalPort()));
		}
		port = getFreePort();
		preferences.httpPort.set(port);
		assertNull(httpServer.error().get());
		assertResponse(200, null, "GET", "/api/v1/ping", "");
	}

}
