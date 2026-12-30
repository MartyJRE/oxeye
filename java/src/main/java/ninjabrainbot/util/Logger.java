package ninjabrainbot.util;

import java.io.File;
import java.util.function.Supplier;

import ninjabrainbot.diagnostics.LogFile;

public class Logger {

	public static boolean enabled = true;

	private static volatile boolean debugMode = false;
	private static volatile LogFile logFile = new LogFile(null);

	/**
	 * Starts writing to the log file, and logs errors that nothing else handles.
	 */
	public static void init() {
		logFile = new LogFile(new File(new File(System.getProperty("user.home"), ".ninjabrainbot"), "ninjabrainbot.log"));
		Thread.UncaughtExceptionHandler previousHandler = Thread.getDefaultUncaughtExceptionHandler();
		Thread.setDefaultUncaughtExceptionHandler((thread, throwable) -> {
			log("Unhandled error", throwable);
			if (previousHandler != null)
				previousHandler.uncaughtException(thread, throwable);
		});
	}

	public static void setDebugMode(boolean debugMode) {
		Logger.debugMode = debugMode;
		log("Debug mode is " + (debugMode ? "on" : "off"));
	}

	public static LogFile logFile() {
		return logFile;
	}

	public static void log(String s) {
		if (enabled)
			System.out.format("[%s] %s\n", Thread.currentThread().getName(), s);
		logFile.append(s);
	}

	public static void log(Object o) {
		log(o == null ? null : o.toString());
	}

	public static void log(String s, Throwable throwable) {
		log(s + ": " + LogFile.stackTrace(throwable));
	}

	/**
	 * Logs details that are only useful for finding out why something went wrong.
	 */
	public static void debug(Supplier<String> message) {
		if (debugMode)
			log(message.get());
	}

}
