package ninjabrainbot.golden;

import java.awt.Color;
import java.io.IOException;
import java.lang.reflect.Field;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Random;

import ninjabrainbot.golden.GoldenJson.Obj;
import ninjabrainbot.gui.style.theme.ConfigurableColor;
import ninjabrainbot.gui.style.theme.CustomTheme;
import ninjabrainbot.gui.themeeditor.ThemeSerializer;
import ninjabrainbot.io.KeyConverter;
import ninjabrainbot.io.preferences.BooleanPreference;
import ninjabrainbot.io.preferences.DoublePreference;
import ninjabrainbot.io.preferences.FloatPreference;
import ninjabrainbot.io.preferences.HotkeyPreference;
import ninjabrainbot.io.preferences.IPreferenceSource;
import ninjabrainbot.io.preferences.IntPreference;
import ninjabrainbot.io.preferences.MultipleChoicePreference;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.StringPreference;
import ninjabrainbot.io.preferences.UnsavedPreferences;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.common.IDetailedPlayerPosition;
import ninjabrainbot.model.datastate.common.ILimitedPlayerPosition;
import ninjabrainbot.model.datastate.divine.Fossil;
import ninjabrainbot.model.datastate.endereye.CoordinateInputSource;
import ninjabrainbot.model.datastate.endereye.F3IData;
import ninjabrainbot.util.MockedClipboardReader;

public class MiscFixtures {

	// ---- parsing -----------------------------------------------------------------------------

	static final String F = "/execute in minecraft:overworld run tp @s 100.50 70.00 -200.25 33.12 -31.43";

	static List<String> parsingInputs() {
		List<String> s = new ArrayList<>();
		String[] curated = {
				F,
				"/execute in minecraft:the_nether run tp @s -12.5 80.0 44.25 -100.0 0.0",
				"/execute in minecraft:the_end run tp @s 0.00 64.00 0.00 90.00 45.00",
				"/execute in minecraft:overworld run tp @s -0.00 -0.00 -0.00 -0.00 -0.00",
				"/execute in overworld run tp @s 1 2 3 4 5",
				"/execute in minecraft:custom_dim run tp @s 1.00 2.00 3.00 4.00 5.00",
				"/execute in minecraft:OVERWORLD run tp @s 1.00 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 1.00 2.00 3.00 4.00 5.00 ",
				"/execute in minecraft:overworld run tp @s 1.00 2.00 3.00 4.00 5.00\n",
				"/execute in minecraft:overworld run tp @s 1.00 2.00 3.00 4.00 5.00\r\n",
				"/execute in minecraft:overworld run tp @s 1.00 2.00 3.00 4.00 5.00  ",
				"/execute in minecraft:overworld run tp @s 1.00 2.00 3.00 4.00  5.00",
				" /execute in minecraft:overworld run tp @s 1.00 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 1.00 2.00 3.00 4.00",
				"/execute in minecraft:overworld run tp @s 1.00 2.00 3.00 4.00 5.00 6.00",
				"/execute at @s run tp @s 1.00 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 1e3 2.00 3e-2 4.00 5.00",
				"/execute in minecraft:overworld run tp @s NaN 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s Infinity 2.00 3.00 -Infinity 5.00",
				"/execute in minecraft:overworld run tp @s inf 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s nan 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 0x1p3 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 0x10 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 1.5f 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 1.5d 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 1.5F 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s +1.5 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s .5 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 5. 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 1,5 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s - 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 1e400 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 4.9e-325 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 1_000 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s \u0661\u0662\u0663 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 1.00 2.00 3.00 4.00 5.00\u00a0",
				"/execute in minecraft:overworld run tp @s 123456789012345678901234567890.123456789 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 0.1000000000000000055511151231257827 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 30000000.00 70.00 -30000000.00 360.00 90.00",
				"/execute in minecraft:overworld run tp @s 1.00 2.00 3.00 -540.50 5.00",
				"/execute in minecraft:the_nether run tp @s 1.00 2.00 3.00 4.00 5.00 extra",
				"/EXECUTE in minecraft:overworld run tp @s 1.00 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 1.00 2.00 3.00 4.00 5.00\t",
				"/execute in minecraft:overworld run tp @s 1.00\t2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s\u0130 1.00 2.00 3.00 4.00 5.00",
				"/execute in minecraft:the_nether run tp @s \u0131 2.00 3.00 4.00 5.00",
				"/execute in minecraft:overworld run tp @s 1.00 2.00 3.00 4.00 5.00".replace("overworld", "overworl\u0131"),
				"/execute in ",
				"/execute in",
				"/execute",
				"",
				" ",
				"hello world",
				// pre-1.12 style
				"100 200 33.3", "100.5 200.5 33.3", "100 200 33.3 2", "100 200 33.3 -3", "100 200 33.3 +2", "100 200 33.3 2.0", "100 200 33.3 1e1",
				"-100 -200 -33.3", "-0 -0 -0", "0.5 0.5 0", "1 2", "1 2 3 4 5", "1  2 3", "1 2 3 ", "1 2 3\n", " 1 2 3",
				"1e3 2 3", "1e3 2e3 3", "1E3 2 3", "NaN 2 3", "Infinity 2 3", "1f 2 3", "1d 2d 3d", "0x10 1 1", "0x1p4 1 1", "1_0 1 1",
				"2147483647 2147483647 0", "1e308 1e308 0", "-1e308 1 1", "180 0 0", "100 200 540", "100.0 200 33", "100 200.0 33", ".5 .5 .5", "5. 5. 5.",
				"1,5 2 3", "\u0661 2 3",
				// F3+I
				"/setblock 5 60 7 minecraft:chest", "/setblock 0 0 0 a", "/setblock 15 0 15 a", "/setblock 16 0 15 a", "/setblock 15 0 16 a", "/setblock -1 0 0 a",
				"/setblock 5 60 7 minecraft:chest ", "/setblock 5 60 7 minecraft:chest\n", "/setblock 5 60 7", "/setblock 5 60 7 a b", "/setblock +5 60 +7 a",
				"/setblock 5.0 60 7 a", "/setblock 5 60.0 7 a", "/setblock 2147483647 0 0 a", "/setblock 2147483648 0 0 a", "/setblock -2147483648 0 0 a",
				"/setblock 05 060 007 a", "/setblock  5 60 7 a", "/setblock 5 60 7 a\u00a0", "/setblock ~ ~ ~ a", "/SETBLOCK 5 60 7 a", "setblock 5 60 7 a",
				"/setblock 5 60 x a", "/setblock \u0665 60 7 a", "/setblock 1_0 60 7 a"
		};
		for (String c : curated)
			s.add(c);
		Random r = new Random(4001);
		String[] bases = { F, "100 200 33.3 2", "/setblock 5 60 7 minecraft:chest", "/execute in minecraft:the_nether run tp @s -12.5 80.0 44.25 -100.0 0.0" };
		for (int i = 0; i < 400; i++) {
			StringBuilder sb = new StringBuilder(bases[r.nextInt(bases.length)]);
			int muts = 1 + r.nextInt(3);
			for (int m = 0; m < muts; m++) {
				if (sb.length() == 0)
					break;
				int pos = r.nextInt(sb.length());
				String alphabet = " .-+e0123456789xXfdNnIi/@,\n\t";
				switch (r.nextInt(4)) {
					case 0: sb.deleteCharAt(pos); break;
					case 1: sb.insert(pos, alphabet.charAt(r.nextInt(alphabet.length()))); break;
					case 2: sb.setCharAt(pos, alphabet.charAt(r.nextInt(alphabet.length()))); break;
					default: {
						int q = Math.min(sb.length(), pos + 1 + r.nextInt(6));
						sb.delete(pos, q);
					}
				}
			}
			s.add(sb.toString());
		}
		return s;
	}

	static Obj parseOnce(String text) {
		MockedClipboardReader clip = new MockedClipboardReader();
		CoordinateInputSource src = new CoordinateInputSource(clip);
		Obj[] result = { null };
		src.whenNewDetailedPlayerPositionInputted().subscribe(p -> result[0] = detailed(p));
		src.whenNewLimitedPlayerPositionInputted().subscribe(p -> result[0] = limited(p));
		src.whenNewF3ILocationInputted().subscribe(p -> result[0] = f3i(p));
		clip.setClipboard(text);
		src.dispose();
		return result[0];
	}

	static Obj detailed(IDetailedPlayerPosition p) {
		return GoldenJson.obj().put("kind", "detailed").put("dimension", p.isInOverworld() ? "OVERWORLD" : p.isInNether() ? "NETHER" : p.isInEnd() ? "END" : "UNKNOWN")
				.put("x", p.xInPlayerDimension()).put("y", p.yInPlayerDimension()).put("z", p.zInPlayerDimension()).put("yaw", p.horizontalAngle())
				.put("pitch", p.verticalAngle());
	}

	static Obj limited(ILimitedPlayerPosition p) {
		return GoldenJson.obj().put("kind", "limited").put("x", p.xInOverworld()).put("z", p.zInOverworld()).put("yaw", p.horizontalAngle())
				.put("correction_increments", p.correctionIncrements());
	}

	static Obj f3i(F3IData d) {
		Fossil f = Fossil.tryCreateFromF3I(d);
		return GoldenJson.obj().put("kind", "f3i").put("x", d.x).put("y", d.y).put("z", d.z).put("fossil_x", f == null ? null : f.x);
	}

	public static void exportParsing(Path dir) throws IOException {
		Locale[] locales = { Locale.ROOT, new Locale("tr", "TR"), Locale.GERMANY, new Locale("ar", "EG"), new Locale("hi", "IN"), Locale.FRANCE, new Locale("th", "TH", "TH") };
		Locale original = Locale.getDefault();
		List<Object> out = GoldenJson.arr();
		List<Object> replay = GoldenJson.arr();
		int accepted = 0, localeDiffs = 0;
		for (String text : parsingInputs()) {
			Locale.setDefault(Locale.ROOT);
			Obj base = parseOnce(text);
			String baseStr = GoldenJson.toString(base);
			Obj perLocale = null;
			for (Locale l : locales) {
				Locale.setDefault(l);
				Obj o = parseOnce(text);
				if (!GoldenJson.toString(o).equals(baseStr)) {
					if (perLocale == null)
						perLocale = GoldenJson.obj();
					perLocale.put(l.toString(), o);
				}
			}
			Locale.setDefault(original);
			if (base != null)
				accepted++;
			if (perLocale != null)
				localeDiffs++;
			Obj e = GoldenJson.obj().put("text", text).put("result", base);
			if (perLocale != null)
				e.put("locale_differences", perLocale);
			out.add(e);
			Obj rp = replayCase(text, base);
			if (rp != null)
				replay.add(rp);
		}
		StringBuilder sb = new StringBuilder("[\n");
		for (int i = 0; i < replay.size(); i++)
			sb.append(GoldenJson.toString(replay.get(i))).append(i + 1 < replay.size() ? ",\n" : "\n");
		sb.append("]\n");
		java.nio.file.Files.createDirectories(dir.resolve("input"));
		java.nio.file.Files.write(dir.resolve("input/clipboard_inputs.json"), sb.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
		System.out.println("parsing: " + out.size() + " inputs, " + accepted + " accepted, " + localeDiffs + " locale-dependent");
		GoldenJson.write(dir.resolve("parsing.json"), GoldenJson.obj().put("seed", 4001).put("locales_checked", GoldenJson.arr("ROOT", "tr_TR", "de_DE", "ar_EG", "hi_IN", "fr_FR", "th_TH_TH")).put("cases", out));
	}

	/**
	 * Shape consumed by the oxeye-input replay test; cases with non-finite numbers are left out as JSON cannot hold them.
	 */
	static Obj replayCase(String text, Obj base) {
		Obj o = GoldenJson.obj().put("input", text);
		if (base == null)
			return o.put("kind", null);
		// Integer.parseInt accepts any Unicode decimal digit; too exotic to require of the Rust parser, still recorded in parsing.json
		if (text.chars().anyMatch(ch -> ch > 0x7f && Character.isDigit(ch)))
			return null;
		for (Object v : base.values())
			if (v instanceof Double && (((Double) v).isNaN() || ((Double) v).isInfinite()))
				return null;
		String kind = (String) base.get("kind");
		o.put("kind", kind);
		switch (kind) {
			case "detailed":
				String dim = (String) base.get("dimension");
				return o.put("x", base.get("x")).put("y", base.get("y")).put("z", base.get("z")).put("horizontal_angle", base.get("yaw"))
						.put("vertical_angle", base.get("pitch")).put("dimension", dim.equals("UNKNOWN") ? null : dim.toLowerCase(Locale.ROOT));
			case "limited":
				return o.put("x", base.get("x")).put("z", base.get("z")).put("horizontal_angle", base.get("yaw")).put("correction_increments", base.get("correction_increments"));
			default:
				return o.put("x", base.get("x")).put("y", base.get("y")).put("z", base.get("z"));
		}
	}

	// ---- keys --------------------------------------------------------------------------------

	public static void exportKeys(Path dir) throws IOException {
		List<Object> toNative = GoldenJson.arr();
		for (int vk = 0; vk <= 0x300; vk++)
			toNative.add(GoldenJson.arr(vk, KeyConverter.convertKeyCodeToNativeKeyCode(vk)));
		List<Object> raw = GoldenJson.arr();
		for (int c = 0; c <= 0xff; c++)
			raw.add(GoldenJson.arr(c, KeyConverter.convertRawMacKeyCode(c)));
		KeyConverter conv = new KeyConverter();
		List<Object> toJava = GoldenJson.arr();
		for (int c = 0; c <= 0x0eff; c++) {
			Object v;
			try {
				v = conv.convertNativeKeyCodeToKeyCode(c);
			} catch (RuntimeException e) {
				v = null;
			}
			toJava.add(GoldenJson.arr(c, v));
		}
		GoldenJson.write(dir.resolve("keys.json"), GoldenJson.obj().put("key_code_to_native", toNative).put("raw_mac_key_code_to_native", raw).put("native_to_java_key_code", toJava));
	}

	// ---- theme -------------------------------------------------------------------------------

	static Obj themeColors(CustomTheme t) {
		Obj o = GoldenJson.obj();
		for (ConfigurableColor cc : t.getConfigurableColors())
			o.put(cc.uid, cc.color.color().getRGB() & 0xffffff);
		o.put("derived_slightly_strong", t.COLOR_SLIGHTLY_STRONG.color().getRGB() & 0xffffff);
		o.put("derived_saturated", t.COLOR_SATURATED.color().getRGB() & 0xffffff);
		o.put("exit_button_hover", t.COLOR_EXIT_BUTTON_HOVER.color().getRGB() & 0xffffff);
		return o;
	}

	public static void exportTheme(Path dir) throws IOException {
		Obj root = GoldenJson.obj();
		CustomTheme def = new CustomTheme();
		List<Object> colors = GoldenJson.arr();
		for (ConfigurableColor cc : def.getConfigurableColors())
			colors.add(GoldenJson.obj().put("uid", cc.uid).put("name", cc.name).put("default_rgb", cc.color.color().getRGB() & 0xffffff));
		root.put("configurable_colors", colors);
		root.put("default_serialized", ThemeSerializer.serialize(def));
		root.put("default_colors", themeColors(def));

		Random r = new Random(5001);
		List<Object> roundTrips = GoldenJson.arr();
		for (int i = 0; i < 300; i++) {
			CustomTheme t = new CustomTheme();
			for (ConfigurableColor cc : t.getConfigurableColors()) {
				int rgb = i == 0 ? 0 : i == 1 ? 0xffffff : r.nextInt(0x1000000);
				cc.color.set(new Color(rgb));
			}
			String ser = ThemeSerializer.serialize(t);
			CustomTheme back = ThemeSerializer.deserialize(ser);
			roundTrips.add(GoldenJson.obj().put("colors", themeColors(t)).put("serialized", ser).put("deserialized_colors", back == null ? null : themeColors(back)));
		}
		root.put("round_trips", roundTrips);

		String valid = ThemeSerializer.serialize(def);
		List<String> inputs = new ArrayList<>();
		inputs.add("");
		inputs.add("a");
		inputs.add("aaaaa");
		inputs.add("a0000");
		inputs.add("a" + "oooo");
		inputs.add("a" + "pppp");
		inputs.add("a" + "////");
		inputs.add("a0000a0000");
		inputs.add("a0000b1111");
		inputs.add("z0000");
		inputs.add("A0000");
		inputs.add("a000");
		inputs.add("a00000");
		inputs.add("a0000b111");
		inputs.add("a0000\u00e9\u00e9\u00e9\u00e9");
		inputs.add("\u00e90000");
		inputs.add(valid);
		inputs.add(valid + "x");
		inputs.add(valid.substring(5));
		inputs.add(valid.substring(0, valid.length() - 5));
		inputs.add(valid + valid.substring(0, 5));
		for (int i = 0; i < 100; i++) {
			StringBuilder sb = new StringBuilder(valid);
			int muts = 1 + r.nextInt(3);
			for (int m = 0; m < muts; m++) {
				int pos = r.nextInt(sb.length());
				switch (r.nextInt(3)) {
					case 0: sb.deleteCharAt(pos); break;
					case 1: sb.setCharAt(pos, (char) (40 + r.nextInt(80))); break;
					default: sb.insert(pos, (char) (46 + r.nextInt(70)));
				}
			}
			inputs.add(sb.toString());
		}
		List<Object> des = GoldenJson.arr();
		for (String in : inputs) {
			CustomTheme t = ThemeSerializer.deserialize(in);
			des.add(GoldenJson.obj().put("input", in).put("colors", t == null ? null : themeColors(t)));
		}
		root.put("deserialize", des);
		GoldenJson.write(dir.resolve("theme.json"), root);
	}

	// ---- preferences -------------------------------------------------------------------------

	static Object field(Object o, String name) throws Exception {
		Field f = o.getClass().getDeclaredField(name);
		f.setAccessible(true);
		return f.get(o);
	}

	static class MapSource implements IPreferenceSource {
		final Map<String, Object> m = new HashMap<>();

		public int getInt(String k, int d) { return (Integer) m.getOrDefault(k, d); }
		public void putInt(String k, int v) { m.put(k, v); }
		public float getFloat(String k, float d) { return (Float) m.getOrDefault(k, d); }
		public void putFloat(String k, float v) { m.put(k, v); }
		public double getDouble(String k, double d) { return (Double) m.getOrDefault(k, d); }
		public void putDouble(String k, double v) { m.put(k, v); }
		public boolean getBoolean(String k, boolean d) { return (Boolean) m.getOrDefault(k, d); }
		public void putBoolean(String k, boolean v) { m.put(k, v); }
		public String getString(String k, String d) { return (String) m.getOrDefault(k, d); }
		public void putString(String k, String v) { m.put(k, v); }
	}

	@SuppressWarnings("unchecked")
	public static void exportPreferences(Path dir) throws Exception {
		NinjabrainBotPreferences p = new NinjabrainBotPreferences(new UnsavedPreferences());
		List<Object> list = GoldenJson.arr();
		for (Field f : NinjabrainBotPreferences.class.getDeclaredFields()) {
			f.setAccessible(true);
			Object v = f.get(p);
			Obj o = GoldenJson.obj().put("field", f.getName());
			if (v instanceof IntPreference)
				o.put("type", "int").put("key", field(v, "key")).put("default", ((IntPreference) v).get());
			else if (v instanceof FloatPreference)
				o.put("type", "f32").put("key", field(v, "key")).put("default", ((FloatPreference) v).get()).put("min", ((FloatPreference) v).min()).put("max", ((FloatPreference) v).max());
			else if (v instanceof DoublePreference)
				o.put("type", "f64").put("key", field(v, "key")).put("default", ((DoublePreference) v).get()).put("min", ((DoublePreference) v).min()).put("max", ((DoublePreference) v).max());
			else if (v instanceof BooleanPreference)
				o.put("type", "bool").put("key", field(v, "key")).put("default", ((BooleanPreference) v).get());
			else if (v instanceof StringPreference)
				o.put("type", "string").put("key", field(v, "key")).put("default", ((StringPreference) v).get());
			else if (v instanceof HotkeyPreference)
				o.put("type", "hotkey").put("key_prefix", field(field(v, "code"), "key").toString().replace("_code", "")).put("default_code", ((HotkeyPreference) v).getCode()).put("default_modifier", ((HotkeyPreference) v).getModifier());
			else if (v instanceof MultipleChoicePreference) {
				Map<Integer, Object> id2 = (Map<Integer, Object>) field(v, "id2choice");
				List<Object> choices = GoldenJson.arr();
				new java.util.TreeMap<>(id2).forEach((id, c) -> choices.add(GoldenJson.arr(id, ((Enum<?>) c).name())));
				o.put("type", "choice").put("key", field(v, "key")).put("default", ((Enum<?>) ((MultipleChoicePreference<?>) v).get()).name()).put("choices", choices);
			} else
				continue;
			list.add(o);
		}
		Obj root = GoldenJson.obj().put("preferences", list).put("final_settings_version", 3);

		// settings upgrade: hotkey code migration (platform dependent), generated on the platform named below
		List<Object> upgrades = GoldenJson.arr();
		int[] codes = { -1, 0x41, 0x72, 0x0e, 0x1e, 0x0f, 0x3b, 0x70, 0x20, 0x2a, 0x10000 | 0x1e, 0x2e, 0xe036, 66, 8, 37, 112 };
		for (int version = 0; version <= 2; version++) {
			for (int code : codes) {
				MapSource src = new MapSource();
				src.m.put("settings_version", version);
				src.m.put("hotkey_increment_code", code);
				src.m.put("hotkey_increment_modifier", 0);
				NinjabrainBotPreferences up;
				Object result;
				try {
					up = new NinjabrainBotPreferences(src);
					result = up.hotkeyIncrement.getCode();
				} catch (Throwable t) {
					result = "error:" + t.getClass().getSimpleName();
				}
				upgrades.add(GoldenJson.obj().put("settings_version", version).put("hotkey_increment_code", code).put("result_code", result));
			}
		}
		root.put("upgrade_platform", System.getProperty("os.name")).put("hotkey_upgrades", upgrades);
		GoldenJson.write(dir.resolve("preferences.json"), root);
	}

}
