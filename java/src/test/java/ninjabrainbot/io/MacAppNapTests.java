package ninjabrainbot.io;

import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledOnOs;
import org.junit.jupiter.api.condition.OS;

public class MacAppNapTests {

	@Test
	@EnabledOnOs(OS.MAC)
	void appNapCanBeDisabled() {
		Assertions.assertTrue(MacAppNap.disable());
	}

}
