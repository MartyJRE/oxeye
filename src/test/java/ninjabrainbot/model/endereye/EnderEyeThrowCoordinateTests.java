package ninjabrainbot.model.endereye;

import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.UnsavedPreferences;
import ninjabrainbot.model.datastate.common.DetailedPlayerPosition;
import ninjabrainbot.model.datastate.common.IPlayerPosition;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.MCDimension;
import ninjabrainbot.model.datastate.endereye.NormalEnderEyeThrow;
import ninjabrainbot.model.datastate.highprecision.BoatEnderEyeThrow;
import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;

class EnderEyeThrowCoordinateTests {

	private final DetailedPlayerPosition netherPosition = new DetailedPlayerPosition(10.5, 64, -20.25, 30, -31, MCDimension.NETHER);
	private final NinjabrainBotPreferences preferences = new NinjabrainBotPreferences(new UnsavedPreferences());

	@Test
	void normalThrow_usesOverworldCoordinates() {
		assertOverworldCoordinates(new NormalEnderEyeThrow(netherPosition, 0));
	}

	@Test
	void boatThrowFromDetailedPosition_usesOverworldCoordinates() {
		assertOverworldCoordinates(new BoatEnderEyeThrow(netherPosition, preferences, 0));
	}

	@Test
	void boatThrowFromPlayerPosition_usesOverworldCoordinates() {
		assertOverworldCoordinates(new BoatEnderEyeThrow((IPlayerPosition) netherPosition, preferences, 0));
	}

	private void assertOverworldCoordinates(IEnderEyeThrow t) {
		assertEquals(84.0, t.xInOverworld(), 1e-9);
		assertEquals(-162.0, t.zInOverworld(), 1e-9);
	}

}
