package ninjabrainbot.io;

import java.awt.Toolkit;
import java.awt.datatransfer.Clipboard;
import java.awt.datatransfer.DataFlavor;
import java.awt.datatransfer.UnsupportedFlavorException;
import java.io.IOException;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.Supplier;

import com.sun.jna.Platform;
import ninjabrainbot.diagnostics.Heartbeat;
import ninjabrainbot.event.IObservable;
import ninjabrainbot.event.ObservableField;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.util.Logger;

public class ClipboardReader implements IClipboardProvider, Runnable {

	private static final int MAX_READS_WITHOUT_TEXT = 5;

	private final NinjabrainBotPreferences preferences;

	final Clipboard clipboard;
	private final Supplier<Long> changeCountSupplier;
	private Long lastReadChangeCount;
	private int readsWithoutText = 0;
	private long lastTextTime = Long.MIN_VALUE / 2;
	int minMillisBetweenSameText = 500;
	private String lastClipboardString;

	private final AtomicBoolean forceReadLater;

	final ObservableField<String> clipboardString;

	public ClipboardReader(NinjabrainBotPreferences preferences) {
		this(preferences, Toolkit.getDefaultToolkit().getSystemClipboard(), new ClipboardChangeCounter());
	}

	ClipboardReader(NinjabrainBotPreferences preferences, Clipboard clipboard, Supplier<Long> changeCountSupplier) {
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
		Long changeCount = changeCountSupplier.get();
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
		if (text == null) {
			// On macOS the text can arrive after the change is counted. Other content, such as images, is not read again forever.
			if (++readsWithoutText >= MAX_READS_WITHOUT_TEXT) {
				readsWithoutText = 0;
				lastReadChangeCount = changeCount;
			}
			return true;
		}
		readsWithoutText = 0;
		lastReadChangeCount = changeCount;

		if (text.length() > 1000)
			text = text.substring(0, 1000);
		// The same text again is a new F3+C if the clipboard was written again, e.g. after a reset. One copy can be counted several times.
		long time = System.nanoTime() / 1_000_000;
		boolean isCopiedAgain = changeCount != null && time - lastTextTime >= minMillisBetweenSameText;
		if (isCopiedAgain || !lastClipboardString.equals(text)) {
			lastTextTime = time;
			lastClipboardString = text;
			Heartbeat.CLIPBOARD_CHANGE.beat();
			clipboardString.setAndAlwaysNotifySubscribers(text);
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

}
