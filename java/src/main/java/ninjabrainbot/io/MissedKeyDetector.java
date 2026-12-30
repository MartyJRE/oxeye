package ninjabrainbot.io;

/**
 * Compares the keys that are physically pressed with the events from the keyboard hook, to find out if the hook has stopped working.
 */
class MissedKeyDetector {

	private static final int TOLERANCE_MILLIS = 500;
	// Events wait for the hotkeys before them, which can take a while
	static final int MAX_DELAY_MILLIS = 2000;
	static final int REQUIRED_MISSES = 2;

	private volatile long lastHookEventTime = Long.MIN_VALUE / 2;
	private long pendingKeyPressTime = -1;
	private int misses = 0;

	void onHookEvent(long time) {
		lastHookEventTime = time;
	}

	/**
	 * Should be called regularly with whether another key has been pressed since the last call. Returns true if the hook has missed several key presses in a row.
	 */
	boolean hasHookStopped(long time, boolean isKeyPressed) {
		if (isKeyPressed && pendingKeyPressTime == -1)
			pendingKeyPressTime = time;

		if (pendingKeyPressTime == -1 || time - pendingKeyPressTime < MAX_DELAY_MILLIS)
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
