package ninjabrainbot.io;

import com.sun.jna.Function;
import com.sun.jna.NativeLibrary;
import com.sun.jna.Pointer;
import ninjabrainbot.util.Logger;

/**
 * macOS slows down the timers of apps with hidden windows, so F3+C would be read late or not at all behind a fullscreen game.
 */
class MacAppNap {

	private static final long USER_INITIATED_ALLOWING_IDLE_SYSTEM_SLEEP = 0x00FFFFFFL & ~(1L << 20);

	/**
	 * Returns whether App Nap was disabled.
	 */
	static boolean disable() {
		try {
			NativeLibrary objectiveC = NativeLibrary.getInstance("objc");
			NativeLibrary.getInstance("/System/Library/Frameworks/Foundation.framework/Foundation");
			Function send = objectiveC.getFunction("objc_msgSend");
			Function getClass = objectiveC.getFunction("objc_getClass");
			Function getSelector = objectiveC.getFunction("sel_registerName");

			Pointer processInfo = send.invokePointer(new Object[] { getClass.invokePointer(new Object[] { "NSProcessInfo" }), getSelector.invokePointer(new Object[] { "processInfo" }) });
			Pointer reason = send.invokePointer(new Object[] { getClass.invokePointer(new Object[] { "NSString" }), getSelector.invokePointer(new Object[] { "stringWithUTF8String:" }), "Reading F3+C and hotkeys" });
			Pointer activity = send.invokePointer(new Object[] { processInfo, getSelector.invokePointer(new Object[] { "beginActivityWithOptions:reason:" }), USER_INITIATED_ALLOWING_IDLE_SYSTEM_SLEEP, reason });
			if (activity == null)
				return false;
			// The activity ends when the object is released
			send.invokePointer(new Object[] { activity, getSelector.invokePointer(new Object[] { "retain" }) });
			return true;
		} catch (RuntimeException | LinkageError e) {
			Logger.log("Failed to disable App Nap: " + e);
			return false;
		}
	}

}
