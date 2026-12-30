package ninjabrainbot.io;

/**
 * Compares the keys that are physically pressed with the events from the keyboard hook, to find out if the hook has stopped working.
 */
class MissedKeyDetector {

	static final int TOLERANCE_MILLIS = 500;
	static final int REQUIRED_MISSES = 2;

	private volatile long lastHookEventTime = Long.MIN_VALUE / 2;
	private long pendingKeyPressTime = -1;
	private boolean wasAnyKeyDown = false;
	private int misses = 0;

	void onHookEvent(long time) {
		lastHookEventTime = time;
	}

	/**
	 * Should be called regularly with whether any key is held. Returns true if the hook has missed several key presses in a row.
	 */
	boolean hasHookStopped(long time, boolean isAnyKeyDown) {
		if (isAnyKeyDown && !wasAnyKeyDown && pendingKeyPressTime == -1)
			pendingKeyPressTime = time;
		wasAnyKeyDown = isAnyKeyDown;

		if (pendingKeyPressTime == -1 || time - pendingKeyPressTime < TOLERANCE_MILLIS)
			return false;

		boolean seenByHook = lastHookEventTime >= pendingKeyPressTime - TOLERANCE_MILLIS;
		pendingKeyPressTime = -1;
		misses = seenByHook ? 0 : misses + 1;
		if (misses < REQUIRED_MISSES)
			return false;
		misses = 0;
		return true;
	}

}
