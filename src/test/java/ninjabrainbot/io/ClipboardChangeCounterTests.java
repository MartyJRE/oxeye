package ninjabrainbot.io;

import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledOnOs;
import org.junit.jupiter.api.condition.OS;

public class ClipboardChangeCounterTests {

	@Test
	void failingSystemCounterIsOnlyTriedOnce() {
		int[] calls = new int[1];
		ClipboardChangeCounter counter = new ClipboardChangeCounter(() -> {
			calls[0]++;
			throw new NoClassDefFoundError();
		});
		Assertions.assertNull(counter.get());
		Assertions.assertNull(counter.get());
		Assertions.assertEquals(1, calls[0]);
	}

	@Test
	@EnabledOnOs({ OS.WINDOWS, OS.MAC })
	void systemCountIsAvailable() {
		Assertions.assertNotNull(new ClipboardChangeCounter().get());
	}

}
