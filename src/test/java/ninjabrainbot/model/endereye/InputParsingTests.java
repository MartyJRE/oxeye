package ninjabrainbot.model.endereye;

import ninjabrainbot.model.datastate.endereye.F3CData;
import ninjabrainbot.model.datastate.endereye.InputData1_12;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;

class InputParsingTests {

	@Test
	void f3c_withFiniteValues_isParsed() {
		assertNotNull(F3CData.tryParseF3CString("/execute in minecraft:overworld run tp @s 100.50 64.00 -200.30 12.34 -31.00"));
	}

	@ParameterizedTest
	@ValueSource(strings = {
			"/execute in minecraft:overworld run tp @s NaN 64.00 -200.30 12.34 -31.00",
			"/execute in minecraft:overworld run tp @s 100.50 Infinity -200.30 12.34 -31.00",
			"/execute in minecraft:overworld run tp @s 100.50 64.00 -Infinity 12.34 -31.00",
			"/execute in minecraft:overworld run tp @s 100.50 64.00 -200.30 NaN -31.00",
			"/execute in minecraft:overworld run tp @s 100.50 64.00 -200.30 12.34 1e400" })
	void f3c_withNonFiniteValues_isRejected(String input) {
		assertNull(F3CData.tryParseF3CString(input));
	}

	@Test
	void input1_12_withFiniteValues_isParsed() {
		assertNotNull(InputData1_12.parseInputString("100.5 -200.3 12.34"));
	}

	@ParameterizedTest
	@ValueSource(strings = { "NaN -200.3 12.34", "100.5 Infinity 12.34", "100.5 -200.3 -Infinity", "1e400 -200.3 12.34 2" })
	void input1_12_withNonFiniteValues_isRejected(String input) {
		assertNull(InputData1_12.parseInputString(input));
	}

}
