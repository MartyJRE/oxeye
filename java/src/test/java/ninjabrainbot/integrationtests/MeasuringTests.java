package ninjabrainbot.integrationtests;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.util.Locale;

import ninjabrainbot.io.gameview.GameView;
import ninjabrainbot.io.preferences.HotkeyPreference;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.UnsavedPreferences;
import ninjabrainbot.io.preferences.enums.AngleAdjustmentType;
import ninjabrainbot.io.preferences.enums.StrongholdModelType;
import ninjabrainbot.model.datastate.endereye.F3CData;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.MCDimension;
import ninjabrainbot.model.datastate.endereye.ThrowTrust;
import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

public class MeasuringTests {

	private static final double ONE_PIXEL = 0.00219796;

	private final IntegrationTestBuilder builder = new IntegrationTestBuilder();
	private final NinjabrainBotPreferences preferences = builder.preferences;

	private void addThrow(double x) {
		builder.setClipboard(String.format(Locale.US, "/execute in minecraft:overworld run tp @s %.2f 70.00 -186.21 138.83 -31.50", x));
	}

	private IEnderEyeThrow lastThrow() {
		return builder.dataState.getThrowList().getLast();
	}

	private double getStandardDeviation() {
		return lastThrow().getStandardDeviation(builder.environmentState.standardDeviationSettings().get());
	}

	private void press(HotkeyPreference hotkey, int times) {
		for (int i = 0; i < times; i++)
			builder.triggerHotkey(hotkey);
	}

	@Test
	void zoomedThrowsHaveTheirOwnStandardDeviation() {
		builder.withRobustModel();
		preferences.sigma.set(0.1f);
		preferences.sigmaZoomed.set(0.005f);
		addThrow(1);
		assertFalse(lastThrow().isZoomed());
		assertEquals(0.1, getStandardDeviation(), 1e-6);

		preferences.angleAdjustmentType.set(AngleAdjustmentType.TALL);
		addThrow(2);
		assertTrue(lastThrow().isZoomed());
		assertEquals(0.005, getStandardDeviation(), 1e-6);
		press(preferences.hotkeyIncrement, 3);
		assertTrue(lastThrow().isZoomed());
		assertEquals(3 * ONE_PIXEL, lastThrow().correction(), 1e-6);

		preferences.angleAdjustmentType.set(AngleAdjustmentType.SUBPIXEL);
		assertTrue(lastThrow().isZoomed(), "Decided when it was measured");
		preferences.strongholdModel.set(StrongholdModelType.CLASSIC);
		assertEquals(0.1, getStandardDeviation(), 1e-6, "As in 1.5.2");
		builder.withRobustModel();
		preferences.sigmaByView.set(false);
		assertEquals(0.1, getStandardDeviation(), 1e-6);
	}

	@Test
	void smallStandardDeviationIsKeptForZoomedThrows() {
		UnsavedPreferences zoomedPlayer = new UnsavedPreferences() {
			@Override
			public float getFloat(String key, float defaultValue) {
				return key.equals("sigma") ? 0.03f : defaultValue;
			}
		};
		assertEquals(0.03f, new NinjabrainBotPreferences(zoomedPlayer).sigmaZoomed.get());
		assertEquals(0.007f, new NinjabrainBotPreferences(new UnsavedPreferences()).sigmaZoomed.get());
	}

	@Test
	void pixelSizeComesFromTheGameViewWhenItWasMeasured() {
		preferences.angleAdjustmentType.set(AngleAdjustmentType.TALL);
		setGameView(8192.0, 30.0);
		addThrow(1);
		setGameView(1000.0, 90.0);
		press(preferences.hotkeyIncrement, 1);
		assertEquals(2 * ONE_PIXEL, lastThrow().correction(), 1e-6);

		setGameView(1440.0, null);
		addThrow(2);
		press(preferences.hotkeyIncrement, 1);
		assertEquals(ONE_PIXEL, lastThrow().correction(), 1e-6, "EyeZoom leaves the window at its normal size");

		addThrow(3);
		preferences.gameFov.set(70f);
		press(preferences.hotkeyIncrement, 1);
		assertTrue(lastThrow().correction() > 2 * ONE_PIXEL);
	}

	@Test
	void detectedValuesAreNotUsedWhenDetectionIsOff() {
		preferences.angleAdjustmentType.set(AngleAdjustmentType.TALL);
		preferences.autoDetectGameView.set(false);
		setGameView(8192.0, 70.0);
		addThrow(1);
		assertNull(lastThrow().gameHeight());
		press(preferences.hotkeyIncrement, 1);
		assertEquals(ONE_PIXEL, lastThrow().correction(), 1e-6);
	}

	@Test
	void tallWindowCountsAsZoomed() {
		builder.gameViewProvider.displayHeight = 1440.0;
		setGameView(1440.0, 70.0);
		addThrow(1);
		assertFalse(lastThrow().isZoomed());
		setGameView(5760.0, 30.0);
		addThrow(2);
		assertTrue(lastThrow().isZoomed());
		preferences.resolutionHeight.set(3000f);
		setGameView(3000.0, 30.0);
		addThrow(3);
		assertTrue(lastThrow().isZoomed(), "The configured height");
	}

	private void setGameView(Double height, Double fov) {
		builder.gameViewProvider.gameView = new GameView(height, true, fov, null, null);
	}

	@Test
	void largerAndSmallerAdjustments() {
		addThrow(1);
		press(preferences.hotkeyIncrementByN, 2);
		press(preferences.hotkeyDecrementByN, 1);
		assertEquals(0.04, lastThrow().correction(), 1e-9);
		assertEquals(4, lastThrow().correctionIncrements());
		press(preferences.hotkeyHalfDecrement, 1);
		assertEquals(0.035, lastThrow().correction(), 1e-9);
		assertEquals(4, lastThrow().correctionIncrements());
		assertEquals(-1, lastThrow().correctionHalfSteps());
		press(preferences.hotkeyUndo, 1);
		assertEquals(0.04, lastThrow().correction(), 1e-9);
	}

	@Test
	void keepingOnlyTheLastThrow() {
		press(preferences.hotkeyKeepLastThrow, 1);
		for (int x = 1; x <= 3; x++)
			addThrow(x);
		press(preferences.hotkeyLock, 1);
		press(preferences.hotkeyKeepLastThrow, 1);
		assertEquals(3, builder.dataState.getThrowList().size());
		press(preferences.hotkeyLock, 1);
		press(preferences.hotkeyKeepLastThrow, 1);
		assertEquals(1, builder.dataState.getThrowList().size());
		assertEquals(3, lastThrow().xInOverworld());
		press(preferences.hotkeyUndo, 1);
		assertEquals(3, builder.dataState.getThrowList().size());
	}

	@Test
	void everythingAboutAThrowIsSavedAndRestored() throws Exception {
		preferences.angleAdjustmentType.set(AngleAdjustmentType.TALL);
		setGameView(8192.0, 40.0);
		addThrow(1);
		press(preferences.hotkeyHalfIncrement, 1);
		builder.toggleThrowTrust(0, ThrowTrust.TRUSTED);
		IEnderEyeThrow saved = lastThrow();

		ByteArrayOutputStream bytes = new ByteArrayOutputStream();
		try (ObjectOutputStream output = new ObjectOutputStream(bytes)) {
			builder.domainModel.serialize(output);
		}
		press(preferences.hotkeyReset, 1);
		builder.domainModel.deserialize(new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray())));
		assertEquals(ThrowTrust.TRUSTED, lastThrow().trust());
		assertTrue(lastThrow().isZoomed());
		assertEquals(1, lastThrow().correctionHalfSteps());
		assertEquals(saved.correction(), lastThrow().correction());
		assertEquals(8192.0, lastThrow().gameHeight());
		assertEquals(40.0, lastThrow().gameFov());
	}

	@Test
	void customWorldNames() {
		assertEquals(MCDimension.NETHER, getDimension("minecraft:survival_nether"));
		assertEquals(MCDimension.END, getDimension("minecraft:survival_the_end"));
		assertEquals(MCDimension.END, getDimension("minecraft:practice_end"));
		assertEquals(MCDimension.OVERWORLD, getDimension("minecraft:survival"));
		assertEquals(MCDimension.OVERWORLD, getDimension("minecraft:overworld"));
		assertEquals(MCDimension.NETHER, getDimension("minecraft:the_nether"));
		assertNull(getDimension("aether:the_aether"));
		assertNull(getDimension("survival"));
		assertNull(getDimension("a:b:c"));
	}

	private static MCDimension getDimension(String world) {
		return F3CData.tryParseF3CString("/execute in " + world + " run tp @s 1 64 2 3 4").dimension;
	}

}
