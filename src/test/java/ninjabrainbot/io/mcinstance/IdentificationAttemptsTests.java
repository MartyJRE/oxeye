package ninjabrainbot.io.mcinstance;

import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.Test;

public class IdentificationAttemptsTests {

	private final IdentificationAttempts attempts = new IdentificationAttempts();

	@Test
	void unrecognizedWindowIsTriedAgainButNotForever() {
		for (int i = 0; i < IdentificationAttempts.MAX_ATTEMPTS; i++)
			Assertions.assertTrue(attempts.shouldIdentify(1, "Loading"));
		Assertions.assertFalse(attempts.shouldIdentify(1, "Loading"));
		Assertions.assertTrue(attempts.shouldIdentify(1, "Minecraft 1.16.1"), "A new title is a new chance");
	}

	@Test
	void identifiedProcessIsNotExaminedUntilFocusMoves() {
		Assertions.assertTrue(attempts.shouldIdentify(1, "Minecraft 1.16.1"));
		attempts.setIdentified();
		Assertions.assertFalse(attempts.shouldIdentify(1, "Minecraft 1.16.1 - Singleplayer"));
		Assertions.assertTrue(attempts.shouldIdentify(2, null));
		Assertions.assertTrue(attempts.shouldIdentify(1, "Minecraft 1.16.1"));
	}

}
