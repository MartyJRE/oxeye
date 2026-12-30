package ninjabrainbot.io;

import java.awt.Toolkit;
import java.awt.datatransfer.Clipboard;
import java.awt.datatransfer.DataFlavor;
import java.awt.datatransfer.UnsupportedFlavorException;
import java.io.IOException;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.Supplier;

import com.sun.jna.Native;
import com.sun.jna.Platform;
import com.sun.jna.win32.StdCallLibrary;
import ninjabrainbot.diagnostics.Heartbeat;
import ninjabrainbot.event.IObservable;
import ninjabrainbot.event.ObservableField;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.util.Logger;

public class ClipboardReader implements IClipboardProvider, Runnable {

	private final NinjabrainBotPreferences preferences;

	final Clipboard clipboard;
	private final Supplier<Integer> changeCountSupplier;
	private Integer lastReadChangeCount;
	private String lastClipboardString;

	private final AtomicBoolean forceReadLater;

	final ObservableField<String> clipboardString;

	public ClipboardReader(NinjabrainBotPreferences preferences) {
		this(preferences, Toolkit.getDefaultToolkit().getSystemClipboard(), ClipboardReader::getClipboardChangeCount);
	}

	ClipboardReader(NinjabrainBotPreferences preferences, Clipboard clipboard, Supplier<Integer> changeCountSupplier) {
		this.preferences = preferences;
		this.clipboard = clipboard;
		this.changeCountSupplier = changeCountSupplier;
		clipboardString = new ObservableField<>(null, true);
		lastClipboardString = "";
		forceReadLater = new AtomicBoolean(false);
	}

	public IObservable<String> clipboardText() {
		return clipboardString;
	}

	public void forceRead() {
		forceReadLater.set(true);
	}

	@Override
	public void run() {
		if (Platform.isMac())
			MacAppNap.disable();
		while (true) {
			poll();
			sleep(100);
		}
	}

	/**
	 * Never throws, no F3+C would be read anymore if the clipboard thread died.
	 */
	void poll() {
		Heartbeat.CLIPBOARD_POLL.beat();
		try {
			boolean alternativeReader = preferences.altClipboardReader.get();
			if (alternativeReader) {
				if (!forceReadLater.getAndSet(false))
					return;
				// Let the game update the clipboard
				sleep(100);
			}
			if (!readClipboard() && alternativeReader)
				forceReadLater.set(true);
		} catch (Throwable e) {
			Logger.log("Failed to handle the clipboard", e);
		}
	}

	/**
	 * Returns false if the clipboard could not be read and should be read again.
	 */
	private boolean readClipboard() {
		// Only one program can have the clipboard open on Windows, opening it all the time can make the game's own F3+C fail
		Integer changeCount = changeCountSupplier.get();
		if (changeCount != null && changeCount.equals(lastReadChangeCount))
			return true;

		String text = null;
		try {
			text = (String) clipboard.getData(DataFlavor.stringFlavor);
		} catch (UnsupportedFlavorException ignored) {
		} catch (IllegalStateException | IOException e) {
			Logger.debug(() -> "The clipboard cannot be read right now: " + e);
			return false;
		}
		lastReadChangeCount = changeCount;
		if (text == null)
			return true;

		if (text.length() > 1000)
			text = text.substring(0, 1000);
		if (!lastClipboardString.equals(text)) {
			lastClipboardString = text;
			Heartbeat.CLIPBOARD_CHANGE.beat();
			clipboardString.set(text);
		}
		return true;
	}

	private static void sleep(int milliseconds) {
		try {
			Thread.sleep(milliseconds);
		} catch (InterruptedException e) {
			e.printStackTrace();
		}
	}

	/**
	 * Returns null if it is unknown.
	 */
	private static Integer getClipboardChangeCount() {
		if (!Platform.isWindows())
			return null;
		int sequenceNumber = User32Clipboard.INSTANCE.GetClipboardSequenceNumber();
		return sequenceNumber == 0 ? null : sequenceNumber;
	}

	private interface User32Clipboard extends StdCallLibrary {
		User32Clipboard INSTANCE = Native.load("user32", User32Clipboard.class);

		int GetClipboardSequenceNumber();
	}

}
