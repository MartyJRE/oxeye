package ninjabrainbot.io.mcinstance.mac;

import java.awt.GraphicsEnvironment;

import ninjabrainbot.io.gameview.WindowHeight;
import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledOnOs;
import org.junit.jupiter.api.condition.OS;

@EnabledOnOs(OS.MAC)
public class MacWindowSizeTests {

	@Test
	void frontmostWindowHasAHeight() {
		int pid = CoreGraphics.getFrontmostOwnerPID();
		Assumptions.assumeTrue(pid > 0 && !GraphicsEnvironment.isHeadless());
		WindowHeight height = MacWindowSize.readHeight(pid);
		// The window can close in between
		Assumptions.assumeTrue(height != null);
		System.out.println("Frontmost window: " + height.pixels + " px, exact: " + height.isExact);
		Assertions.assertTrue(height.pixels >= 0);
	}

	@Test
	void processWithoutWindowHasNoHeight() {
		Assertions.assertNull(MacWindowSize.readHeight(-5));
	}

}
