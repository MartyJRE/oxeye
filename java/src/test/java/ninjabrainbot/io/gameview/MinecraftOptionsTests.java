package ninjabrainbot.io.gameview;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

public class MinecraftOptionsTests {

	private static Double fov(String text) {
		return MinecraftOptions.parse(text).getFovInDegrees();
	}

	@Test
	void linesAreParsed() {
		MinecraftOptions options = MinecraftOptions.parse("version:3465\nfov:0.5\nlang:en_us\nresourcePacks:[\"vanilla\"]\nkey_key.command:key.keyboard.slash\nbroken line\n");
		assertEquals("en_us", options.get("lang"));
		assertEquals("[\"vanilla\"]", options.get("resourcePacks"));
		assertEquals("key.keyboard.slash", options.get("key_key.command"));
		assertEquals(90, options.getFovInDegrees());
	}

	@Test
	void fovIsConvertedToDegrees() {
		assertEquals(90, fov("fov:90.0"));
		assertEquals(30, fov("fov:-1.0"));
		assertEquals(110, fov("fov:1.0\r\n"));
		assertEquals(70, fov("fov:0.0"));
		assertEquals(50, fov("fov:-0.5"));
		assertEquals(70, fov("fov:70"));
		assertEquals(30, fov("fov:30.0"));
		assertEquals(110, fov("fov:110"));
		assertNull(fov("fov:abc"));
		assertNull(fov(""));
	}

	@Test
	void nonFiniteNumbersAreNotValues() {
		for (String text : new String[] { "fov:NaN", "fov:nan", "fov:inf", "fov:Infinity", "fov:-infinity", "fov:-Infinity", "fov:1e999" })
			assertNull(fov(text), text);
	}

}
