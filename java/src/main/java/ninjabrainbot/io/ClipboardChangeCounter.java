package ninjabrainbot.io;

import java.util.function.Supplier;

import com.sun.jna.Function;
import com.sun.jna.Native;
import com.sun.jna.NativeLibrary;
import com.sun.jna.Platform;
import com.sun.jna.Pointer;
import com.sun.jna.win32.StdCallLibrary;
import ninjabrainbot.util.Logger;

/**
 * Asks the operating system how many times the clipboard has been written, which does not require opening it.
 */
class ClipboardChangeCounter implements Supplier<Long> {

	private Supplier<Long> systemCounter;

	ClipboardChangeCounter() {
		this(Platform.isWindows() ? ClipboardChangeCounter::getWindowsCount : Platform.isMac() ? ClipboardChangeCounter::getMacCount : null);
	}

	ClipboardChangeCounter(Supplier<Long> systemCounter) {
		this.systemCounter = systemCounter;
	}

	/**
	 * Returns null if it is unknown.
	 */
	@Override
	public Long get() {
		if (systemCounter == null)
			return null;
		try {
			return systemCounter.get();
		} catch (Throwable e) {
			// The clipboard can still be read without the counter
			Logger.log("Cannot count clipboard changes: " + e);
			systemCounter = null;
			return null;
		}
	}

	private static Long getWindowsCount() {
		int sequenceNumber = User32Clipboard.INSTANCE.GetClipboardSequenceNumber();
		return sequenceNumber == 0 ? null : (long) sequenceNumber;
	}

	private static Long getMacCount() {
		return MacPasteboard.changeCount();
	}

	private interface User32Clipboard extends StdCallLibrary {
		User32Clipboard INSTANCE = Native.load("user32", User32Clipboard.class);

		int GetClipboardSequenceNumber();
	}

	private static class MacPasteboard {
		private static final Function SEND = NativeLibrary.getInstance("objc").getFunction("objc_msgSend");
		private static final Pointer CHANGE_COUNT = selector("changeCount");
		private static final Pointer GENERAL_PASTEBOARD = getGeneralPasteboard();

		static long changeCount() {
			return SEND.invokeLong(new Object[] { GENERAL_PASTEBOARD, CHANGE_COUNT });
		}

		private static Pointer getGeneralPasteboard() {
			NativeLibrary.getInstance("/System/Library/Frameworks/AppKit.framework/AppKit");
			Pointer pasteboardClass = NativeLibrary.getInstance("objc").getFunction("objc_getClass").invokePointer(new Object[] { "NSPasteboard" });
			Pointer pasteboard = SEND.invokePointer(new Object[] { pasteboardClass, selector("generalPasteboard") });
			if (pasteboard == null)
				throw new IllegalStateException("There is no pasteboard");
			return SEND.invokePointer(new Object[] { pasteboard, selector("retain") });
		}

		private static Pointer selector(String name) {
			return NativeLibrary.getInstance("objc").getFunction("sel_registerName").invokePointer(new Object[] { name });
		}
	}

}
