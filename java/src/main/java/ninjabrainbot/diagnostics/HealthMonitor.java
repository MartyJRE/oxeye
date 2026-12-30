package ninjabrainbot.diagnostics;

import java.util.EnumSet;
import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.Stream;

import javax.swing.SwingUtilities;

import ninjabrainbot.util.Logger;

/**
 * Writes to the log when a part of the application gets stuck, and what all threads were doing at the time.
 */
public class HealthMonitor implements Runnable {

	private static final int INTERVAL_MILLIS = 2000;
	private static final int STATUS_INTERVAL_MILLIS = 60 * 1000;

	private final Set<Heartbeat> stalled = EnumSet.noneOf(Heartbeat.class);
	private long lastCheck = System.nanoTime();
	private long lastStatus = System.nanoTime();

	public static void start() {
		Thread thread = new Thread(new HealthMonitor(), "Health monitor");
		thread.setDaemon(true);
		thread.start();
	}

	@Override
	public void run() {
		while (true) {
			try {
				Thread.sleep(INTERVAL_MILLIS);
				check();
			} catch (InterruptedException e) {
				return;
			} catch (RuntimeException e) {
				Logger.log("Health check failed", e);
			}
		}
	}

	private void check() {
		SwingUtilities.invokeLater(Heartbeat.UI::beat);
		double secondsSinceLastCheck = (System.nanoTime() - lastCheck) / 1e9;
		lastCheck = System.nanoTime();
		if (secondsSinceLastCheck > 10) {
			Logger.log(String.format("The whole application was paused for %.0f s, e.g. because the computer was asleep", secondsSinceLastCheck));
			return;
		}
		updateStalled();
		if ((System.nanoTime() - lastStatus) / 1_000_000 > STATUS_INTERVAL_MILLIS) {
			lastStatus = System.nanoTime();
			Logger.debug(() -> "Status: " + Stream.of(Heartbeat.values()).map(Heartbeat::toString).collect(Collectors.joining("; ")));
		}
	}

	void updateStalled() {
		for (Heartbeat heartbeat : Heartbeat.values()) {
			if (heartbeat.isStalled() && stalled.add(heartbeat))
				Logger.log("STUCK: " + heartbeat + "\n" + ThreadDump.create());
			else if (!heartbeat.isStalled() && stalled.remove(heartbeat))
				Logger.log("Working again: " + heartbeat);
		}
	}

}
