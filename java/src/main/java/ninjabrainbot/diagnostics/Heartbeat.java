package ninjabrainbot.diagnostics;

import java.util.concurrent.atomic.AtomicLong;

/**
 * Things that happen while the application works, with when and how often they did. Those with a stall limit happen regularly, so
 * something is stuck if they don't.
 */
public enum Heartbeat {

	CLIPBOARD_POLL("Clipboard checked", 15),
	INSTANCE_POLL("Minecraft window checked", 15),
	GAME_VIEW_POLL("Game view checked", 15),
	UI("Window responded", 10),
	CLIPBOARD_CHANGE("Clipboard text changed", 0),
	F3C("F3+C read", 0),
	KEY_EVENT("Any key seen by the keyboard hook", 0),
	HOTKEY("Hotkey triggered", 0);

	final String description;
	final int stallLimitSeconds;

	private final AtomicLong count = new AtomicLong();
	private volatile long lastTime = 0;

	Heartbeat(String description, int stallLimitSeconds) {
		this.description = description;
		this.stallLimitSeconds = stallLimitSeconds;
	}

	public void beat() {
		lastTime = System.nanoTime();
		count.incrementAndGet();
	}

	long count() {
		return count.get();
	}

	double secondsSinceLast() {
		return (System.nanoTime() - lastTime) / 1e9;
	}

	/**
	 * Never true for something that has not started.
	 */
	boolean isStalled() {
		return stallLimitSeconds > 0 && count() > 0 && secondsSinceLast() > stallLimitSeconds;
	}

	@Override
	public String toString() {
		return count() == 0 ? description + ": never" : String.format(java.util.Locale.ROOT, "%s: %.1f s ago (%d times)", description, secondsSinceLast(), count());
	}

}
