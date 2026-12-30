package ninjabrainbot.io.mcinstance.windows;

import com.sun.jna.Pointer;
import com.sun.jna.platform.win32.User32;
import com.sun.jna.platform.win32.WinDef.HWND;
import ninjabrainbot.io.gameview.WindowHeight;
import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledOnOs;
import org.junit.jupiter.api.condition.OS;

@EnabledOnOs(OS.WINDOWS)
public class WindowSizeTests {

	@Test
	void desktopWindowHasAHeight() {
		WindowHeight height = WindowSize.readClientHeight(User32.INSTANCE.GetDesktopWindow());
		Assertions.assertNotNull(height);
		Assertions.assertTrue(height.pixels > 0);
	}

	@Test
	void missingWindowHasNoHeight() {
		Assertions.assertNull(WindowSize.readClientHeight(new HWND(Pointer.createConstant(1))));
	}

}
