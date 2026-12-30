package ninjabrainbot.model.boat;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;

import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.UnsavedPreferences;
import ninjabrainbot.io.preferences.enums.DefaultBoatType;
import ninjabrainbot.model.ModelState;
import ninjabrainbot.model.actions.boat.ResetBoatStateAction;
import ninjabrainbot.model.actions.common.ResetAction;
import ninjabrainbot.model.datastate.highprecision.BoatState;
import ninjabrainbot.util.TestUtils;
import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

public class BoatStateTests {

	private static NinjabrainBotPreferences preferences(DefaultBoatType defaultBoatType) {
		NinjabrainBotPreferences preferences = new NinjabrainBotPreferences(new UnsavedPreferences());
		preferences.usePreciseAngle.set(true);
		preferences.defaultBoatType.set(defaultBoatType);
		return preferences;
	}

	private static void setBoat(ModelState model, boolean entering, Float angle, BoatState state) {
		model.actionExecutor.executeImmediately(() -> {
			model.dataState.boatDataState().enteringBoat().set(entering);
			model.dataState.boatDataState().boatAngle().set(angle);
			model.dataState.boatDataState().boatState().set(state);
		});
	}

	private static ModelState saveAndRestore(ModelState saved, NinjabrainBotPreferences preferences) throws Exception {
		ByteArrayOutputStream bytes = new ByteArrayOutputStream();
		ObjectOutputStream objectOutputStream = new ObjectOutputStream(bytes);
		saved.domainModel.serialize(objectOutputStream);
		objectOutputStream.flush();
		ModelState restored = new ModelState(preferences);
		restored.domainModel.deserialize(new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray())));
		restored.onStateRestored();
		return restored;
	}

	private static ModelState modelWithThrow(NinjabrainBotPreferences preferences) {
		ModelState model = new ModelState(preferences);
		TestUtils.addDummyEnderEyeThrow(model.domainModel, model.dataState);
		return model;
	}

	private static void assertBoat(ModelState model, BoatState state, Float angle) {
		assertEquals(state, model.dataState.boatDataState().boatState().get());
		assertEquals(angle, model.dataState.boatDataState().boatAngle().get());
	}

	@Test
	void greenBoatCanBeResetAfterItsAngleWasMeasuredAsZero() {
		ModelState model = new ModelState(preferences(DefaultBoatType.GREEN));
		setBoat(model, true, null, BoatState.MEASURING);
		setBoat(model, false, 0f, BoatState.VALID);
		model.actionExecutor.executeImmediately(new ResetAction(model.domainModel));
		assertBoat(model, BoatState.VALID, 0f);
	}

	@Test
	void greenBoatCanBeResetAfterRestart() throws Exception {
		NinjabrainBotPreferences preferences = preferences(DefaultBoatType.GREEN);
		ModelState model = saveAndRestore(modelWithThrow(preferences), preferences);
		model.actionExecutor.executeImmediately(new ResetBoatStateAction(model.dataState));
		assertBoat(model, BoatState.VALID, 0f);
	}

	@Test
	void validBoatWithoutAngleIsNotRestored() throws Exception {
		NinjabrainBotPreferences preferences = preferences(DefaultBoatType.GRAY);
		ModelState model = modelWithThrow(preferences);
		setBoat(model, false, null, BoatState.VALID);
		ModelState restored = saveAndRestore(model, preferences);
		assertBoat(restored, BoatState.NONE, null);
		assertEquals(1, restored.dataState.getThrowList().size());

		restored.domainModel.deleteHistory();
		TestUtils.addDummyEnderEyeThrow(restored.domainModel, restored.dataState);
		restored.domainModel.undoUnderWriteLock();
		assertBoat(restored, BoatState.NONE, null);
	}

	@Test
	void consistentBoatIsRestored() throws Exception {
		NinjabrainBotPreferences preferences = preferences(DefaultBoatType.GRAY);
		ModelState model = modelWithThrow(preferences);
		setBoat(model, false, 1.40625f, BoatState.VALID);
		assertBoat(saveAndRestore(model, preferences), BoatState.VALID, 1.40625f);
	}

	@Test
	void boatIsNotRestoredWhenBoatMeasurementsAreOff() throws Exception {
		ModelState model = modelWithThrow(preferences(DefaultBoatType.GRAY));
		setBoat(model, false, 1.40625f, BoatState.VALID);
		NinjabrainBotPreferences preferences = preferences(DefaultBoatType.GRAY);
		preferences.usePreciseAngle.set(false);
		assertBoat(saveAndRestore(model, preferences), BoatState.NONE, null);
	}

	@Test
	void untouchedDefaultBoatFollowsTheCurrentDefaultWhenRestored() throws Exception {
		ModelState model = new ModelState(preferences(DefaultBoatType.GREEN));
		assertBoat(saveAndRestore(model, preferences(DefaultBoatType.GRAY)), BoatState.NONE, null);
	}

	@Test
	void changingTheDefaultBoatTypeAppliesWithoutRestart() {
		NinjabrainBotPreferences preferences = preferences(DefaultBoatType.GREEN);
		ModelState model = new ModelState(preferences);
		assertBoat(model, BoatState.VALID, 0f);
		TestUtils.addDummyEnderEyeThrow(model.domainModel, model.dataState);
		preferences.defaultBoatType.set(DefaultBoatType.BLUE);
		assertBoat(model, BoatState.MEASURING, null);
		TestUtils.addDummyEnderEyeThrow(model.domainModel, model.dataState);
		model.domainModel.undoUnderWriteLock();
		model.domainModel.undoUnderWriteLock();
		assertBoat(model, BoatState.MEASURING, null);
		assertEquals(1, model.dataState.getThrowList().size());
		setBoat(model, false, 1.40625f, BoatState.VALID);
		preferences.defaultBoatType.set(DefaultBoatType.GRAY);
		assertBoat(model, BoatState.VALID, 1.40625f);
		model.actionExecutor.executeImmediately(new ResetAction(model.domainModel));
		assertBoat(model, BoatState.NONE, null);
		assertNull(model.dataState.boatDataState().boatAngle().get());
	}

	@Test
	void failingSubscriberDoesNotKeepOthersFromBeingNotified() {
		ModelState model = new ModelState(preferences(DefaultBoatType.GRAY));
		boolean[] notified = new boolean[2];
		model.dataState.boatDataState().enteringBoat().subscribe(__ -> {
			throw new IllegalStateException("Subscriber failed");
		});
		model.dataState.boatDataState().boatState().subscribe(__ -> notified[0] = true);
		model.domainModel.whenModified().subscribe(__ -> notified[1] = true);
		assertThrows(IllegalStateException.class, () -> setBoat(model, true, null, BoatState.MEASURING));
		assertTrue(notified[0]);
		assertTrue(notified[1]);
	}

}
