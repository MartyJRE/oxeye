package ninjabrainbot.io.mcinstance.windows;

import com.sun.jna.Native;
import com.sun.jna.Pointer;
import com.sun.jna.platform.win32.User32;
import com.sun.jna.platform.win32.WinDef.HWND;
import com.sun.jna.platform.win32.WinDef.RECT;
import com.sun.jna.win32.StdCallLibrary;
import ninjabrainbot.io.gameview.WindowHeight;

class WindowSize {

	private static final Pointer PER_MONITOR_AWARE_V2 = Pointer.createConstant(-4);

	private interface User32Dpi extends StdCallLibrary {
		User32Dpi INSTANCE = Native.load("user32", User32Dpi.class);

		Pointer SetThreadDpiAwarenessContext(Pointer dpiContext);
	}

	/**
	 * Returns null if the window does not exist anymore.
	 */
	static WindowHeight readClientHeight(HWND window) {
		// Windows scales the size to the DPI awareness of the calling thread, only an aware thread gets physical pixels
		Pointer previousContext = setDpiContext(PER_MONITOR_AWARE_V2);
		try {
			RECT rect = new RECT();
			if (!User32.INSTANCE.IsWindow(window) || !User32.INSTANCE.GetClientRect(window, rect))
				return null;
			return new WindowHeight(Math.max(0, rect.bottom - rect.top), true);
		} finally {
			if (previousContext != null)
				setDpiContext(previousContext);
		}
	}

	private static Pointer setDpiContext(Pointer context) {
		try {
			return User32Dpi.INSTANCE.SetThreadDpiAwarenessContext(context);
		} catch (UnsatisfiedLinkError e) {
			// Does not exist before Windows 10 version 1607
			return null;
		}
	}

}
