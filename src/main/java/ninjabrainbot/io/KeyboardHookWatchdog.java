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
	private static final int REINSTALL_INTERVAL_MILLIS = 10 * 1000;
	private static final int FIRST_KEY = 0x08; // The codes before are mouse buttons
	private static final int LAST_KEY = 0xFE;

	private final MissedKeyDetector missedKeyDetector = new MissedKeyDetector();

	static void start() {
		KeyboardHookWatchdog watchdog = new KeyboardHookWatchdog();
		GlobalScreen.addNativeKeyListener(watchdog);
		Thread thread = new Thread(watchdog, "Keyboard hook watchdog");
		thread.setDaemon(true);
		thread.start();
	}

	@Override
	public void nativeKeyPressed(NativeKeyEvent nativeKeyEvent) {
		missedKeyDetector.onHookEvent(currentTimeMillis());
	}

	@Override
	public void nativeKeyReleased(NativeKeyEvent nativeKeyEvent) {
		missedKeyDetector.onHookEvent(currentTimeMillis());
	}

	@Override
	public void run() {
		while (true) {
			try {
				Thread.sleep(POLL_INTERVAL_MILLIS);
				if (missedKeyDetector.hasHookStopped(currentTimeMillis(), isAnyKeyDown())) {
					Logger.log("The keyboard hook has stopped working, installing it again");
					reinstallHook();
					Thread.sleep(REINSTALL_INTERVAL_MILLIS);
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

	private static boolean isAnyKeyDown() {
		for (int key = FIRST_KEY; key <= LAST_KEY; key++) {
			if ((User32.INSTANCE.GetAsyncKeyState(key) & 0x8000) != 0)
				return true;
		}
		return false;
	}

	private static long currentTimeMillis() {
		return System.nanoTime() / 1_000_000;
	}

}
