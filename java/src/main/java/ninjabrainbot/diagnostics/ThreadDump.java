package ninjabrainbot.diagnostics;

import java.util.Map;
import java.util.TreeMap;

class ThreadDump {

	private static final int MAX_FRAMES = 12;

	static String create() {
		TreeMap<String, String> threads = new TreeMap<>();
		for (Map.Entry<Thread, StackTraceElement[]> entry : Thread.getAllStackTraces().entrySet()) {
			Thread thread = entry.getKey();
			StackTraceElement[] frames = entry.getValue();
			if (frames.length == 0)
				continue;
			StringBuilder text = new StringBuilder("\"" + thread.getName() + "\" " + thread.getState() + "\n");
			for (int i = 0; i < Math.min(frames.length, MAX_FRAMES); i++)
				text.append("    at ").append(frames[i]).append("\n");
			threads.put(thread.getName() + thread.getId(), text.toString());
		}
		return String.join("", threads.values());
	}

}
