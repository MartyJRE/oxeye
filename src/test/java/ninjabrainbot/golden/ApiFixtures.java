package ninjabrainbot.golden;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.InetSocketAddress;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;

import com.sun.net.httpserver.HttpServer;
import ninjabrainbot.Main;
import ninjabrainbot.golden.GoldenJson.Obj;
import ninjabrainbot.golden.SessionFixtures.Session;
import ninjabrainbot.io.api.ApiV1HttpHandler;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Responses of the HTTP API v1 (a real server on an ephemeral port) for scripted sessions, as exact bytes.
 */
public class ApiFixtures {

	static final String[] QUERIES = { "stronghold", "all-advancements", "blind", "divine", "boat", "information-messages" };

	static class Api implements AutoCloseable {
		final HttpServer server;
		final ApiV1HttpHandler handler;
		final ExecutorService executor = Executors.newFixedThreadPool(1);
		final int port;

		Api(Session s) throws IOException {
			handler = new ApiV1HttpHandler(s.b.dataState, s.b.domainModel, s.messages, executor);
			server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
			server.createContext("/api/v1", handler);
			server.setExecutor(executor);
			server.start();
			port = server.getAddress().getPort();
		}

		Obj request(String method, String path) throws IOException {
			HttpURLConnection c = (HttpURLConnection) new URL("http://127.0.0.1:" + port + path).openConnection();
			c.setRequestMethod(method);
			int status = c.getResponseCode();
			InputStream in = status >= 400 ? c.getErrorStream() : c.getInputStream();
			String body = in == null ? "" : new String(in.readAllBytes(), StandardCharsets.UTF_8);
			Obj headers = GoldenJson.obj();
			for (String name : new String[] { "Access-Control-Allow-Origin", "Content-Type", "Transfer-Encoding", "Content-Length", "Connection" })
				headers.put(name, c.getHeaderField(name));
			return GoldenJson.obj().put("method", method).put("path", path).put("status", status).put("headers", headers).put("body", body);
		}

		@Override
		public void close() {
			handler.dispose();
			server.stop(0);
			executor.shutdownNow();
		}
	}

	public static void export(Path dir, double scale) throws IOException, InterruptedException {
		exportQueries(dir, (int) (30 * scale), (int) (20 * scale), (int) (30 * scale));
		exportHttp(dir);
		exportSse(dir);
	}

	private static JSONArray scenarios(Path dir, String file) throws IOException {
		return new JSONObject(Files.readString(dir.resolve(file))).getJSONArray("scenarios");
	}

	private static Session replay(JSONObject scenario, Api[] apiOut, boolean withApi, java.util.function.Consumer<Integer> afterStep) throws IOException {
		Session s = new Session();
		if (withApi)
			apiOut[0] = new Api(s);
		JSONArray ops = scenario.getJSONArray("ops");
		int step = 0;
		for (int i = 0; i < ops.length(); i++) {
			JSONObject op = ops.getJSONObject(i);
			if (op.getString("op").equals("set")) {
				s.setting(op.getString("name"), op.get("value"));
			} else {
				s.op(op.getString("op"), op.optString("text", null), false);
				afterStep.accept(step++);
			}
		}
		return s;
	}

	/**
	 * For each recorded step of the selected session scenarios, the body of every stateful query.
	 */
	static void exportQueries(Path dir, int pipeline, int information, int allAdvancements) throws IOException {
		List<Object> out = GoldenJson.arr();
		out.addAll(queryScenarios(scenarios(dir, "pipeline.json"), "pipeline.json", pipeline, false));
		out.addAll(queryScenarios(scenarios(dir, "information.json"), "information.json", information, true));
		out.addAll(queryScenarios(scenarios(dir, "all_advancements.json"), "all_advancements.json", allAdvancements, false));
		out.addAll(queryScenarios(handcrafted(), "handcrafted", 100, false));
		GoldenJson.write(dir.resolve("api").resolve("queries.json"), GoldenJson.obj().put("version", Main.VERSION).put("scenarios", out));
	}

	private static List<Object> queryScenarios(JSONArray scenarios, String file, int count, boolean lastStepOnly) throws IOException {
		List<Object> out = new ArrayList<>();
		for (int n = 0; n < Math.min(count, scenarios.length()); n++) {
			JSONObject scenario = scenarios.getJSONObject(n);
			int stepCount = 0;
			for (int i = 0; i < scenario.getJSONArray("ops").length(); i++)
				if (!scenario.getJSONArray("ops").getJSONObject(i).getString("op").equals("set"))
					stepCount++;
			final int total = stepCount;
			List<Object> steps = GoldenJson.arr();
			Api[] api = new Api[1];
			Session[] session = new Session[1];
			try {
				session[0] = replay(scenario, api, true, step -> {
					if (lastStepOnly && step != total - 1)
						return;
					Obj responses = GoldenJson.obj();
					try {
						for (String q : QUERIES)
							responses.put(q, api[0].request("GET", "/api/v1/" + q).get("body"));
					} catch (IOException e) {
						throw new RuntimeException(e);
					}
					steps.add(GoldenJson.obj().put("step", step).put("responses", responses));
				});
			} finally {
				if (api[0] != null)
					api[0].close();
			}
			out.add(GoldenJson.obj().put("id", scenario.getString("id")).put("source", file).put("ops", GoldenJson.arr(jsonToList(scenario.getJSONArray("ops")).toArray())).put("steps", steps));
		}
		return out;
	}

	private static final String BOAT_SETTINGS = "{\"op\":\"set\",\"name\":\"use_precise_angle\",\"value\":true},{\"op\":\"set\",\"name\":\"sigma_boat\",\"value\":0.001},"
			+ "{\"op\":\"set\",\"name\":\"sensitivity\",\"value\":0.065292805},{\"op\":\"set\",\"name\":\"resolution_height\",\"value\":16384},"
			+ "{\"op\":\"set\",\"name\":\"angle_adjustment_type\",\"value\":\"TALL\"}";

	private static String clip(String text) {
		return "{\"op\":\"clipboard\",\"text\":\"" + text + "\"}";
	}

	private static String hotkey(String name) {
		return "{\"op\":\"" + name + "\"}";
	}

	private static JSONObject scenario(String id, String... ops) {
		return new JSONObject("{\"id\":\"" + id + "\",\"ops\":[" + String.join(",", ops) + "]}");
	}

	/**
	 * Sessions for the corners the random ones rarely reach: blind, divine and boat results and their changes.
	 */
	static JSONArray handcrafted() {
		String nether1 = "/execute in minecraft:the_nether run tp @s -217.82 85.00 6.88 -133.68 81.14";
		String nether2 = "/execute in minecraft:the_nether run tp @s 120.5 70.00 -300.25 10.5 5.0";
		String overworld1 = "/execute in minecraft:overworld run tp @s 1213.26 71.00 -318.63 -45.53 -31.39";
		String overworld2 = "/execute in minecraft:overworld run tp @s 1212.65 69.00 -318.01 -45.53 -31.52";
		JSONArray out = new JSONArray();
		out.put(scenario("hand_blind", clip(nether1), clip(nether2), clip(overworld1), hotkey("reset"), clip(nether1), hotkey("undo"), hotkey("redo")));
		out.put(scenario("hand_blind_divine", clip("/setblock 5 73 0 minecraft:bone_block[axis=y]"), clip(nether1), clip(nether2), hotkey("reset"), clip(nether2)));
		out.put(scenario("hand_divine", clip("/setblock 5 73 0 minecraft:bone_block[axis=y]"), clip("/setblock 11 73 0 minecraft:bone_block[axis=y]"),
				clip(overworld1), clip(overworld2), hotkey("reset"), clip("/setblock -4 73 3 minecraft:bone_block[axis=y]"), hotkey("undo")));
		out.put(scenario("hand_boat", BOAT_SETTINGS, hotkey("boat"), clip("/execute in minecraft:overworld run tp @s 1274.04 92.55 1064.56 -77.34375 32.82"),
				hotkey("increment"), hotkey("mod360"), hotkey("boat"), clip("/execute in minecraft:overworld run tp @s 1301.5 92.55 1090.25 -80.15625 32.82"), hotkey("reset")));
		out.put(scenario("hand_stronghold", "{\"op\":\"set\",\"name\":\"sigma_alt\",\"value\":0.005}", "{\"op\":\"set\",\"name\":\"use_alt_std\",\"value\":true}",
				clip(overworld1), clip(overworld2), hotkey("alt_std"), hotkey("increment"), hotkey("lock"), hotkey("decrement"), hotkey("lock"), hotkey("undo")));
		out.put(scenario("hand_information", "{\"op\":\"set\",\"name\":\"mc_version\",\"value\":\"PRE_119\"}",
				clip("/execute in minecraft:overworld run tp @s 2408 65.00 8 0 -31.87"), clip("/execute in minecraft:overworld run tp @s 2408 65.00 9 0.02 -31.87")));
		return out;
	}

	private static List<Object> jsonToList(JSONArray array) {
		List<Object> list = new ArrayList<>();
		for (int i = 0; i < array.length(); i++) {
			Object o = array.get(i);
			if (o instanceof JSONObject) {
				Obj obj = GoldenJson.obj();
				JSONObject jo = (JSONObject) o;
				// keep the original key order (op, then text/name/value)
				for (String key : new String[] { "op", "name", "value", "text" })
					if (jo.has(key))
						obj.put(key, jo.get(key) instanceof java.math.BigDecimal ? (Object) ((java.math.BigDecimal) jo.get(key)).doubleValue() : jo.get(key));
				list.add(obj);
			} else {
				list.add(o);
			}
		}
		return list;
	}

	/**
	 * Routing, status codes and headers.
	 */
	static void exportHttp(Path dir) throws IOException {
		Session s = new Session();
		List<Object> out = GoldenJson.arr();
		try (Api api = new Api(s)) {
			String[][] requests = {
					{ "GET", "/api/v1/ping" }, { "GET", "/api/v1/ping/" }, { "GET", "/api/v1//ping" }, { "GET", "/api/v1/version" },
					{ "GET", "/api/v1/boat" }, { "GET", "/api/v1/boat?x=1&y=2" }, { "GET", "/api/v1/stronghold" },
					{ "GET", "/api/v1/information-messages" }, { "POST", "/api/v1/ping" }, { "HEAD", "/api/v1/ping" }, { "OPTIONS", "/api/v1/boat" },
					{ "GET", "/api/v1" }, { "GET", "/api/v1/" }, { "GET", "/api/v1/nothing" }, { "GET", "/api/v1/ping/events" },
					{ "GET", "/api/v1/version/events" }, { "GET", "/api/v1/boat/other" }, { "GET", "/api/v1/boat/events/more" },
					{ "GET", "/api/v1xyz" }, { "GET", "/api/v1xyz/ping" }, { "GET", "/api/v1/%70ing" }, { "GET", "/" }, { "GET", "/api" }, { "GET", "/api/v2/ping" },
					{ "GET", "/other" } };
			for (String[] r : requests)
				out.add(api.request(r[0], r[1]));
		}
		GoldenJson.write(dir.resolve("api").resolve("http.json"), GoldenJson.obj().put("version", Main.VERSION).put("requests", out));
	}

	/**
	 * Event streams: the data lines a subscriber receives while a session runs.
	 */
	static void exportSse(Path dir) throws IOException, InterruptedException {
		List<Object> out = GoldenJson.arr();
		String[] queries = { "stronghold", "boat", "information-messages", "all-advancements", "blind", "divine" };
		JSONArray pipeline = scenarios(dir, "pipeline.json");
		JSONArray aa = scenarios(dir, "all_advancements.json");
		JSONArray hand = handcrafted();
		int n = 0;
		for (String query : queries) {
			for (int k = 0; k < 4; k++) {
				JSONObject scenario = (query.equals("all-advancements") ? aa : pipeline).getJSONObject(k * 3 + 1);
				out.add(sseScenario(scenario, query, "sse_" + n++));
			}
		}
		String[] handQueries = { "blind", "blind", "divine", "boat", "stronghold", "information-messages", "all-advancements" };
		int[] handScenarios = { 0, 1, 2, 3, 4, 5, 0 };
		for (int i = 0; i < handQueries.length; i++)
			out.add(sseScenario(hand.getJSONObject(handScenarios[i]), handQueries[i], "sse_" + n++));
		GoldenJson.write(dir.resolve("api").resolve("sse.json"), GoldenJson.obj().put("scenarios", out));
	}

	private static Obj sseScenario(JSONObject scenario, String query, String id) throws IOException, InterruptedException {
		Session s = new Session();
		List<Object> events = GoldenJson.arr();
		{
			Api api = new Api(s);
			HttpURLConnection c = (HttpURLConnection) new URL("http://127.0.0.1:" + api.port + "/api/v1/" + query + "/events").openConnection();
			int status = c.getResponseCode();
			String contentType = c.getHeaderField("Content-Type");
			Thread reader = new Thread(() -> {
				try {
					ByteArrayOutputStream raw = new ByteArrayOutputStream();
					InputStream in = c.getInputStream();
					byte[] buf = new byte[4096];
					int len;
					while ((len = in.read(buf)) > 0)
						raw.write(buf, 0, len);
					String all = raw.toString(StandardCharsets.UTF_8);
					for (String part : all.split("\n\n"))
						if (!part.isEmpty())
							events.add(part.startsWith("data: ") ? part.substring(6) : part);
				} catch (IOException ignored) {
				}
			});
			reader.start();
			// let the initial event go out before the session starts
			Thread.sleep(100);
			JSONArray ops = scenario.getJSONArray("ops");
			for (int i = 0; i < ops.length(); i++) {
				JSONObject op = ops.getJSONObject(i);
				if (op.getString("op").equals("set"))
					s.setting(op.getString("name"), op.get("value"));
				else
					s.op(op.getString("op"), op.optString("text", null), false);
			}
			api.executor.shutdown();
			api.executor.awaitTermination(30, TimeUnit.SECONDS);
			Thread.sleep(100);
			api.close();
			reader.join(5000);
			return GoldenJson.obj().put("id", id).put("query", query).put("status", status).put("content_type", contentType)
					.put("source_id", scenario.getString("id")).put("ops", GoldenJson.arr(jsonToList(ops).toArray())).put("events", events);
		}
	}

}
