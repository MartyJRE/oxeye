package ninjabrainbot.diagnostics;

import java.awt.GraphicsDevice;
import java.awt.GraphicsEnvironment;
import java.lang.management.ManagementFactory;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

import com.github.kwhat.jnativehook.GlobalScreen;
import ninjabrainbot.Main;
import ninjabrainbot.io.gameview.IGameViewProvider;
import ninjabrainbot.io.mcinstance.IActiveInstanceProvider;
import ninjabrainbot.io.mcinstance.MinecraftInstance;
import ninjabrainbot.io.preferences.BooleanPreference;
import ninjabrainbot.io.preferences.DoublePreference;
import ninjabrainbot.io.preferences.FloatPreference;
import ninjabrainbot.io.preferences.HotkeyPreference;
import ninjabrainbot.io.preferences.IntPreference;
import ninjabrainbot.io.preferences.MultipleChoicePreference;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.model.datastate.IDataState;
import ninjabrainbot.util.Logger;

/**
 * Everything needed to find out what went wrong, as text that can be pasted.
 */
public class DebugReport {

	private static final int MAX_LOG_LINES = 600;

	private final NinjabrainBotPreferences preferences;
	private final IDataState dataState;
	private final IActiveInstanceProvider activeInstanceProvider;
	private final IGameViewProvider gameViewProvider;

	public DebugReport(NinjabrainBotPreferences preferences, IDataState dataState, IActiveInstanceProvider activeInstanceProvider, IGameViewProvider gameViewProvider) {
		this.gameViewProvider = gameViewProvider;
		this.preferences = preferences;
		this.dataState = dataState;
		this.activeInstanceProvider = activeInstanceProvider;
	}

	public String create() {
		StringBuilder report = new StringBuilder("```\n");
		section(report, "Ninjabrain Bot debug report", this::describeSystem);
		section(report, "Health", this::describeHealth);
		section(report, "State", this::describeState);
		section(report, "Settings", this::describeSettings);
		section(report, "Log", () -> String.join("\n", Logger.logFile().recentLines(MAX_LOG_LINES)));
		section(report, "Threads", ThreadDump::create);
		return Privacy.redact(report.append("```\n").toString());
	}

	private interface Section {
		String create() throws Exception;
	}

	/**
	 * A part that fails must not take the rest of the report with it.
	 */
	private static void section(StringBuilder report, String title, Section section) {
		report.append("== ").append(title).append(" ==\n");
		try {
			report.append(section.create().trim());
		} catch (Exception | LinkageError e) {
			report.append("Failed: ").append(LogFile.stackTrace(e));
		}
		report.append("\n\n");
	}

	private String describeSystem() {
		List<String> lines = new ArrayList<>();
		lines.add("Version: " + Main.VERSION);
		lines.add("System: " + System.getProperty("os.name") + " " + System.getProperty("os.version") + " " + System.getProperty("os.arch"));
		lines.add("Java: " + System.getProperty("java.version") + " (" + System.getProperty("java.vendor") + ")");
		lines.add("Running for: " + ManagementFactory.getRuntimeMXBean().getUptime() / 60000 + " min");
		Runtime runtime = Runtime.getRuntime();
		lines.add("Memory: " + (runtime.totalMemory() - runtime.freeMemory()) / (1024 * 1024) + " of " + runtime.maxMemory() / (1024 * 1024) + " MB");
		if (!GraphicsEnvironment.isHeadless()) {
			for (GraphicsDevice device : GraphicsEnvironment.getLocalGraphicsEnvironment().getScreenDevices()) {
				java.awt.Rectangle bounds = device.getDefaultConfiguration().getBounds();
				lines.add(String.format(Locale.ROOT, "Screen: %dx%d at %d,%d, scale %.2f", bounds.width, bounds.height, bounds.x, bounds.y, device.getDefaultConfiguration().getDefaultTransform().getScaleX()));
			}
		}
		return String.join("\n", lines);
	}

	private String describeHealth() {
		List<String> lines = new ArrayList<>();
		for (Heartbeat heartbeat : Heartbeat.values())
			lines.add((heartbeat.isStalled() ? "STUCK  " : "       ") + heartbeat);
		lines.add("Keyboard hook installed: " + GlobalScreen.isNativeHookRegistered());
		return String.join("\n", lines);
	}

	private String describeState() {
		List<String> lines = new ArrayList<>();
		lines.add("Locked: " + dataState.locked().get());
		lines.add("Eye throws: " + dataState.getThrowList().size());
		lines.add("Showing: " + dataState.resultType().get());
		lines.add("All advancements mode: " + dataState.allAdvancementsDataState().allAdvancementsModeEnabled().get());
		lines.add("Boat: " + dataState.boatDataState().boatState().get() + ", angle " + dataState.boatDataState().boatAngle().get());
		MinecraftInstance instance = activeInstanceProvider.activeMinecraftInstance().get();
		lines.add("Minecraft: " + (instance == null ? "not detected" : instance.minecraftDirectory + ", version " + instance.getMcVersion() + ", ranked " + instance.isRanked));
		lines.add("Game view: " + gameViewProvider.current() + ", display height " + gameViewProvider.displayHeight());
		lines.add("World: " + activeInstanceProvider.activeMinecraftWorld().get());
		return String.join("\n", lines);
	}

	private String describeSettings() throws IllegalAccessException {
		List<String> lines = new ArrayList<>();
		for (Field field : NinjabrainBotPreferences.class.getFields()) {
			String value = describePreference(field.get(preferences));
			if (value != null)
				lines.add(field.getName() + " = " + value);
		}
		return String.join("\n", lines);
	}

	private static String describePreference(Object preference) {
		if (preference instanceof HotkeyPreference) {
			HotkeyPreference hotkey = (HotkeyPreference) preference;
			return hotkey.getCode() == -1 ? null : "key " + hotkey.getCode() + ", modifiers " + hotkey.getModifier();
		}
		if (preference instanceof BooleanPreference)
			return "" + ((BooleanPreference) preference).get();
		if (preference instanceof IntPreference)
			return "" + ((IntPreference) preference).get();
		if (preference instanceof FloatPreference)
			return "" + ((FloatPreference) preference).get();
		if (preference instanceof DoublePreference)
			return "" + ((DoublePreference) preference).get();
		if (preference instanceof MultipleChoicePreference)
			return "" + ((MultipleChoicePreference<?>) preference).get();
		return null;
	}

}
