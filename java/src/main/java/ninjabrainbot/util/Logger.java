package ninjabrainbot.util;

import java.io.File;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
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
			ConsolePrinter.print("[" + Thread.currentThread().getName() + "] " + s);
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

	/**
	 * Prints on a separate thread. Printing blocks while text is selected in a Windows console, and callers can hold the lock that every input needs.
	 */
	private static class ConsolePrinter {
		private static final BlockingQueue<String> QUEUE = new ArrayBlockingQueue<>(1000);

		static {
			Thread thread = new Thread(() -> {
				try {
					while (true)
						System.out.println(QUEUE.take());
				} catch (InterruptedException ignored) {
				}
			}, "Console printer");
			thread.setDaemon(true);
			thread.start();
		}

		static void print(String line) {
			QUEUE.offer(line);
		}
	}

}
