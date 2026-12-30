package ninjabrainbot.io.api;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URL;
import java.nio.charset.StandardCharsets;

import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.UnsavedPreferences;
import ninjabrainbot.model.ModelState;
import ninjabrainbot.model.information.InformationMessageList;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

public class NinjabrainBotHttpServerTests {

	private int port;
	private NinjabrainBotPreferences preferences;
	private NinjabrainBotHttpServer httpServer;

	@BeforeEach
	void startServer() throws IOException {
		try (ServerSocket serverSocket = new ServerSocket(0)) {
			port = serverSocket.getLocalPort();
		}
		preferences = new NinjabrainBotPreferences(new UnsavedPreferences());
		preferences.enableHttpServer.set(true);
		preferences.httpPort.set(port);
		ModelState model = new ModelState(preferences);
		httpServer = new NinjabrainBotHttpServer(model.dataState, model.domainModel, new InformationMessageList(), preferences, __ -> {
		});
	}

	@AfterEach
	void stopServer() {
		httpServer.dispose();
	}

	private void assertServerAnswers() throws IOException {
		HttpURLConnection connection = (HttpURLConnection) new URL("http://127.0.0.1:" + port + "/api/v1/ping").openConnection();
		connection.setConnectTimeout(2000);
		connection.setReadTimeout(2000);
		try (BufferedReader reader = new BufferedReader(new InputStreamReader(connection.getInputStream()))) {
			Assertions.assertFalse(reader.readLine().isEmpty());
		}
	}

	private Socket send(String request) throws IOException, InterruptedException {
		Socket socket = new Socket(InetAddress.getByName("127.0.0.1"), port);
		socket.getOutputStream().write(request.getBytes(StandardCharsets.US_ASCII));
		socket.getOutputStream().flush();
		Thread.sleep(200);
		return socket;
	}

	@Test
	void requestWithStalledBodyDoesNotBlockOthers() throws Exception {
		try (Socket ignored = send("POST /api/v1/ping HTTP/1.1\r\nHost: localhost\r\nContent-Length: 5000\r\n\r\n")) {
			assertServerAnswers();
		}
	}

	@Test
	void requestWithStalledHeadersDoesNotBlockOthers() throws Exception {
		try (Socket ignored = send("GET /api/v1/ping HTTP/1.1\r\nHost: loc")) {
			assertServerAnswers();
		}
	}

	@Test
	void serverCanBeRestarted() throws Exception {
		assertServerAnswers();
		preferences.enableHttpServer.set(false);
		Assertions.assertThrows(IOException.class, this::assertServerAnswers);
		preferences.enableHttpServer.set(true);
		assertServerAnswers();
	}

}
