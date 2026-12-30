package ninjabrainbot.io;

import com.github.kwhat.jnativehook.GlobalScreen;
import com.github.kwhat.jnativehook.NativeHookException;
import com.github.kwhat.jnativehook.keyboard.NativeKeyEvent;
import com.github.kwhat.jnativehook.keyboard.NativeKeyListener;
import com.sun.jna.platform.win32.User32;
import ninjabrainbot.util.Logger;

/**
 * Windows silently removes a keyboard hook that responds too slowly, which happens when a game uses all of the CPU. No hotkey works after that,
 * so this installs the hook again when it misses key presses.
 */
class KeyboardHookWatchdog implements NativeKeyListener, Runnable {

	private static final int POLL_INTERVAL_MILLIS = 50;
	private static final int MIN_REINSTALL_INTERVAL_MILLIS = 10 * 1000;
	private static final int MAX_REINSTALL_INTERVAL_MILLIS = 10 * 60 * 1000;
	private static final int FIRST_KEY = 0x08; // The codes before are mouse buttons
	private static final int LAST_KEY = 0xFE;

	private final MissedKeyDetector missedKeyDetector = new MissedKeyDetector();
	private final boolean[] isKeyDown = new boolean[LAST_KEY + 1];
	private volatile int reinstallInterval = MIN_REINSTALL_INTERVAL_MILLIS;

	static void start() {
		KeyboardHookWatchdog watchdog = new KeyboardHookWatchdog();
		GlobalScreen.addNativeKeyListener(watchdog);
		Thread thread = new Thread(watchdog, "Keyboard hook watchdog");
		thread.setDaemon(true);
		thread.start();
	}

	@Override
	public void nativeKeyPressed(NativeKeyEvent nativeKeyEvent) {
		onHookEvent();
	}

	@Override
	public void nativeKeyReleased(NativeKeyEvent nativeKeyEvent) {
		onHookEvent();
	}

	private void onHookEvent() {
		missedKeyDetector.onHookEvent(currentTimeMillis());
		reinstallInterval = MIN_REINSTALL_INTERVAL_MILLIS;
	}

	@Override
	public void run() {
		while (true) {
			try {
				Thread.sleep(POLL_INTERVAL_MILLIS);
				if (missedKeyDetector.hasHookStopped(currentTimeMillis(), isKeyPressed())) {
					Logger.log("The keyboard hook has stopped working, installing it again");
					reinstallHook();
					Thread.sleep(reinstallInterval);
					// It does not help when the hook is not allowed to see the keys, e.g. those for a program running as administrator
					reinstallInterval = Math.min(2 * reinstallInterval, MAX_REINSTALL_INTERVAL_MILLIS);
				}
			} catch (InterruptedException e) {
				return;
			} catch (NativeHookException | RuntimeException e) {
				Logger.log("Failed to check the keyboard hook: " + e);
			}
		}
	}

	static void reinstallHook() throws NativeHookException {
		GlobalScreen.unregisterNativeHook();
		// Unregistering shuts down the event dispatcher, and it is only replaced when registering if there is none
		GlobalScreen.setEventDispatcher(null);
		GlobalScreen.registerNativeHook();
	}

	/**
	 * Whether a key has been pressed since the last call. Keys that are held, such as those for walking, do not count.
	 */
	private boolean isKeyPressed() {
		boolean isAnyPressed = false;
		for (int key = FIRST_KEY; key <= LAST_KEY; key++) {
			boolean isDown = (User32.INSTANCE.GetAsyncKeyState(key) & 0x8000) != 0;
			isAnyPressed |= isDown && !isKeyDown[key];
			isKeyDown[key] = isDown;
		}
		return isAnyPressed;
	}

	private static long currentTimeMillis() {
		return System.nanoTime() / 1_000_000;
	}

}
