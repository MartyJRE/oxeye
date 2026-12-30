package ninjabrainbot.io;

import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.Test;

public class MissedKeyDetectorTests {

	private final MissedKeyDetector detector = new MissedKeyDetector();
	private long time = 0;

	private boolean pressKey(boolean isHookWorking) {
		time += 1000;
		boolean hasStopped = detector.hasHookStopped(time, true);
		for (int i = 0; i < 50; i++) {
			time += 50;
			if (isHookWorking && i == 30)
				detector.onHookEvent(time);
			hasStopped |= detector.hasHookStopped(time, false);
		}
		return hasStopped;
	}

	@Test
	void workingHookIsNotReported() {
		for (int i = 0; i < 1000; i++)
			Assertions.assertFalse(pressKey(true));
	}

	@Test
	void stoppedHookIsReportedAfterRepeatedMisses() {
		Assertions.assertFalse(pressKey(true));
		Assertions.assertFalse(pressKey(false));
		Assertions.assertTrue(pressKey(false));
		Assertions.assertFalse(pressKey(false), "The count starts again after the hook was reinstalled");
	}

	@Test
	void singleMissIsForgiven() {
		for (int i = 0; i < 10; i++) {
			Assertions.assertFalse(pressKey(false));
			Assertions.assertFalse(pressKey(true));
		}
	}

	@Test
	void noKeysMeansNothingIsMissed() {
		for (int i = 0; i < 1000; i++)
			Assertions.assertFalse(detector.hasHookStopped(time += 1000, false));
	}

}
