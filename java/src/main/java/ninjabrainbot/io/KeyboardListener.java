package ninjabrainbot.io;

import java.awt.event.KeyEvent;
import java.util.function.Consumer;

import com.github.kwhat.jnativehook.GlobalScreen;
import com.github.kwhat.jnativehook.NativeHookException;
import com.github.kwhat.jnativehook.keyboard.NativeKeyEvent;
import com.github.kwhat.jnativehook.keyboard.NativeKeyListener;
import com.sun.jna.Platform;
import ninjabrainbot.diagnostics.Heartbeat;
import ninjabrainbot.io.preferences.BooleanPreference;
import ninjabrainbot.io.preferences.HotkeyPreference;
import ninjabrainbot.util.Logger;

public class KeyboardListener implements NativeKeyListener {

	public static boolean registered = false;
	public static KeyboardListener instance;

	private final BooleanPreference useAltClipboardReader;

	Consumer<NativeKeyEvent> consumer;
	final ClipboardReader clipboardReader;
	boolean f3Held = false;

	public static void preInit() {
		try {
			System.setProperty("jnativehook.lib.path", System.getProperty("java.io.tmpdir"));
			GlobalScreen.registerNativeHook();
			registered = true;
		} catch (UnsatisfiedLinkError er) {
			Logger.log("Cannot load the keyboard hook, hotkeys will not work", er);
		} catch (NativeHookException ex) {
			Logger.log("Cannot install the keyboard hook, hotkeys will not work", ex);
		}
		Runtime.getRuntime().addShutdownHook(new Thread() {
			@Override
			public void run() {
				try {
					GlobalScreen.unregisterNativeHook();
				} catch (NativeHookException e) {
					e.printStackTrace();
				}
			}
		});
	}

	public static void init(ClipboardReader clipboardReader, BooleanPreference useAltClipboardReader) {
		if (registered) {
			instance = new KeyboardListener(clipboardReader, useAltClipboardReader);
			GlobalScreen.addNativeKeyListener(instance);
			if (Platform.isWindows())
				KeyboardHookWatchdog.start();
		}
	}

	KeyboardListener(ClipboardReader clipboardReader, BooleanPreference useAltClipboardReader) {
		super();
		this.clipboardReader = clipboardReader;
		this.useAltClipboardReader = useAltClipboardReader;
	}

	public synchronized void setConsumer(Consumer<NativeKeyEvent> consumer) {
		if (this.consumer != null) {
			this.consumer.accept(null);
		}
		this.consumer = consumer;
	}

	public synchronized void cancelConsumer() {
		if (this.consumer != null) {
			this.consumer.accept(null);
			this.consumer = null;
		}
	}

	@Override
	public void nativeKeyPressed(NativeKeyEvent nativeKeyEvent) {
		Heartbeat.KEY_EVENT.beat();
		int keyCode = nativeKeyEvent.getKeyCode();
		if (keyCode == NativeKeyEvent.VC_SHIFT || keyCode == NativeKeyEvent.VC_CONTROL || keyCode == NativeKeyEvent.VC_ALT)
			return;

		if (consumer != null) {
			consumer.accept(nativeKeyEvent);
			consumer = null;
			return;
		}
		for (HotkeyPreference hotkeyPreference : HotkeyPreference.hotkeys) {
			if (hotkeyPreference.isKeyEventMatching(nativeKeyEvent)) {
				Heartbeat.HOTKEY.beat();
				Logger.debug(() -> "Hotkey: " + hotkeyPreference.getName());
				try {
					hotkeyPreference.execute();
				} catch (RuntimeException e) {
					Logger.log("Hotkey " + hotkeyPreference.getName() + " failed", e);
				}
			}
		}
		// Alt clipboard reader
		if (useAltClipboardReader.get()) {
			if (isF3(nativeKeyEvent)) {
				f3Held = true;
			} else if (f3Held && isC(nativeKeyEvent)) {
				clipboardReader.forceRead();
			}
		}
	}

	// The raw code is only the same as Java's on Windows
	private static boolean isF3(NativeKeyEvent nativeKeyEvent) {
		return nativeKeyEvent.getKeyCode() == NativeKeyEvent.VC_F3 || Platform.isWindows() && nativeKeyEvent.getRawCode() == KeyEvent.VK_F3;
	}

	private static boolean isC(NativeKeyEvent nativeKeyEvent) {
		return nativeKeyEvent.getKeyCode() == NativeKeyEvent.VC_C || Platform.isWindows() && nativeKeyEvent.getRawCode() == KeyEvent.VK_C;
	}

	@Override
	public void nativeKeyReleased(NativeKeyEvent e) {
		if (useAltClipboardReader.get() && isF3(e)) {
			f3Held = false;
		}
	}
}
