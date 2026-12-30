package ninjabrainbot.io.api;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.List;

import com.sun.net.httpserver.Headers;
import com.sun.net.httpserver.HttpExchange;

/**
 * Handles the requests that change something: action/*, input-keys and input-clipboard.
 */
class ApiControlHttpHandler {

	private static final int MAX_BODY_BYTES = 16 * 1024;

	private final ApiControl control;

	/**
	 * @param control can be null, then every request is refused
	 */
	ApiControlHttpHandler(ApiControl control) {
		this.control = control;
	}

	/**
	 * Returns false if the path is not one of these requests.
	 */
	boolean tryHandle(HttpExchange exchange, List<String> subdirectories) throws IOException {
		String type = subdirectories.isEmpty() ? "" : subdirectories.get(0);
		boolean isAction = type.equals("action") && subdirectories.size() == 2 && ApiControl.getHotkeyNameOfAction(subdirectories.get(1)) != null;
		boolean isInput = (type.equals("input-keys") || type.equals("input-clipboard")) && subdirectories.size() == 1;
		if (!isAction && !isInput)
			return false;

		// Web pages can make browsers send a GET without marking it, e.g. as the address of an image
		if (!exchange.getRequestMethod().equals("POST")) {
			exchange.getResponseHeaders().add("Allow", "POST");
			respond(exchange, HttpURLConnection.HTTP_BAD_METHOD, "Method Not Allowed");
			return true;
		}
		if (control == null || !control.isAllowed()) {
			respond(exchange, HttpURLConnection.HTTP_FORBIDDEN, "API control is switched off in the settings");
			return true;
		}
		Headers headers = exchange.getRequestHeaders();
		if (!ApiControl.isLocalRequest(exchange.getRemoteAddress().getAddress(), headers.getFirst("Origin"), headers.getFirst("Sec-Fetch-Site"), headers.getFirst("Host"))) {
			respond(exchange, HttpURLConnection.HTTP_FORBIDDEN, "API control only accepts requests made on this computer");
			return true;
		}
		String body = readBody(exchange.getRequestBody());
		if (body == null) {
			respond(exchange, HttpURLConnection.HTTP_BAD_REQUEST, "Unreadable or too large request body");
			return true;
		}

		if (type.equals("input-clipboard")) {
			control.inputClipboard(body);
			respond(exchange, HttpURLConnection.HTTP_OK, "copied");
			return true;
		}
		List<String> hotkeyNames = isAction ? Collections.singletonList(ApiControl.getHotkeyNameOfAction(subdirectories.get(1))) : ApiControl.parseInputKeys(body);
		if (hotkeyNames == null) {
			respond(exchange, HttpURLConnection.HTTP_BAD_REQUEST, "Invalid request body");
			return true;
		}
		control.pressHotkeys(hotkeyNames);
		respond(exchange, HttpURLConnection.HTTP_OK, "success");
		return true;
	}

	/**
	 * Returns null if the body is too large or not text.
	 */
	private static String readBody(InputStream inputStream) throws IOException {
		ByteArrayOutputStream body = new ByteArrayOutputStream();
		byte[] buffer = new byte[4096];
		int length;
		while ((length = inputStream.read(buffer)) != -1) {
			body.write(buffer, 0, length);
			if (body.size() > MAX_BODY_BYTES)
				return null;
		}
		try {
			return StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(body.toByteArray())).toString();
		} catch (CharacterCodingException e) {
			return null;
		}
	}

	private static void respond(HttpExchange exchange, int status, String text) throws IOException {
		byte[] body = text.getBytes(StandardCharsets.UTF_8);
		exchange.getResponseHeaders().add("Content-Type", "text/plain; charset=UTF-8");
		if (exchange.getRequestMethod().equals("HEAD")) {
			exchange.sendResponseHeaders(status, -1);
			exchange.close();
			return;
		}
		exchange.sendResponseHeaders(status, body.length);
		try (OutputStream outputStream = exchange.getResponseBody()) {
			outputStream.write(body);
		}
	}

}
