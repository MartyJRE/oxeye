package ninjabrainbot.golden;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Minimal deterministic JSON writer: insertion-ordered objects, Double.toString numbers, ASCII-only output.
 */
public class GoldenJson {

	public static class Obj extends LinkedHashMap<String, Object> {
		public Obj put(String key, Object value) {
			super.put(key, value);
			return this;
		}
	}

	public static Obj obj() {
		return new Obj();
	}

	public static List<Object> arr() {
		return new ArrayList<>();
	}

	public static List<Object> arr(Object... items) {
		List<Object> list = new ArrayList<>();
		for (Object item : items)
			list.add(item);
		return list;
	}

	/**
	 * Writes root (an Obj) with one line per top-level array element, so diffs stay readable.
	 */
	public static void write(Path file, Obj root) throws IOException {
		StringBuilder sb = new StringBuilder();
		sb.append("{\n");
		int i = 0;
		for (Map.Entry<String, Object> e : root.entrySet()) {
			sb.append('"').append(e.getKey()).append("\":");
			if (e.getValue() instanceof List) {
				List<?> list = (List<?>) e.getValue();
				sb.append("[\n");
				for (int j = 0; j < list.size(); j++) {
					append(sb, list.get(j));
					sb.append(j + 1 < list.size() ? ",\n" : "\n");
				}
				sb.append("]");
			} else {
				append(sb, e.getValue());
			}
			sb.append(++i < root.size() ? ",\n" : "\n");
		}
		sb.append("}\n");
		Files.createDirectories(file.getParent());
		Files.write(file, sb.toString().getBytes(StandardCharsets.UTF_8));
	}

	public static String toString(Object o) {
		StringBuilder sb = new StringBuilder();
		append(sb, o);
		return sb.toString();
	}

	private static void append(StringBuilder sb, Object o) {
		if (o == null) {
			sb.append("null");
		} else if (o instanceof Boolean || o instanceof Integer || o instanceof Long) {
			sb.append(o);
		} else if (o instanceof Float) {
			appendDouble(sb, ((Float) o).doubleValue());
		} else if (o instanceof Double) {
			appendDouble(sb, (Double) o);
		} else if (o instanceof String) {
			appendString(sb, (String) o);
		} else if (o instanceof Enum) {
			appendString(sb, ((Enum<?>) o).name());
		} else if (o instanceof Map) {
			sb.append('{');
			boolean first = true;
			for (Map.Entry<?, ?> e : ((Map<?, ?>) o).entrySet()) {
				if (!first)
					sb.append(',');
				first = false;
				appendString(sb, (String) e.getKey());
				sb.append(':');
				append(sb, e.getValue());
			}
			sb.append('}');
		} else if (o instanceof List) {
			sb.append('[');
			boolean first = true;
			for (Object item : (List<?>) o) {
				if (!first)
					sb.append(',');
				first = false;
				append(sb, item);
			}
			sb.append(']');
		} else if (o instanceof double[]) {
			sb.append('[');
			double[] a = (double[]) o;
			for (int i = 0; i < a.length; i++) {
				if (i > 0)
					sb.append(',');
				appendDouble(sb, a[i]);
			}
			sb.append(']');
		} else if (o instanceof int[]) {
			sb.append('[');
			int[] a = (int[]) o;
			for (int i = 0; i < a.length; i++) {
				if (i > 0)
					sb.append(',');
				sb.append(a[i]);
			}
			sb.append(']');
		} else {
			throw new IllegalArgumentException("Unsupported type " + o.getClass());
		}
	}

	private static void appendDouble(StringBuilder sb, double d) {
		if (Double.isNaN(d))
			sb.append("\"NaN\"");
		else if (Double.isInfinite(d))
			sb.append(d > 0 ? "\"Infinity\"" : "\"-Infinity\"");
		else
			sb.append(Double.toString(d));
	}

	private static void appendString(StringBuilder sb, String s) {
		sb.append('"');
		for (int i = 0; i < s.length(); i++) {
			char c = s.charAt(i);
			switch (c) {
				case '"':
					sb.append("\\\"");
					break;
				case '\\':
					sb.append("\\\\");
					break;
				case '\n':
					sb.append("\\n");
					break;
				case '\r':
					sb.append("\\r");
					break;
				case '\t':
					sb.append("\\t");
					break;
				default:
					if (c < 0x20 || c > 0x7e)
						sb.append(String.format("\\u%04x", (int) c));
					else
						sb.append(c);
			}
		}
		sb.append('"');
	}

}
