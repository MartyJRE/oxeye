package ninjabrainbot.model.datastate.highprecision;

import ninjabrainbot.io.preferences.enums.DefaultBoatType;
import ninjabrainbot.model.domainmodel.DataComponent;
import ninjabrainbot.model.domainmodel.IDataComponent;
import ninjabrainbot.model.domainmodel.IDomainModel;

public class BoatDataState implements IBoatDataState {

	private final DataComponent<Boolean> enteringBoat;
	private final DataComponent<Boolean> reducingModulo360;
	private final DataComponent<Float> boatAngle;
	private final DataComponent<BoatState> boatState;

	public BoatDataState(IDomainModel domainModel) {
		this(domainModel, DefaultBoatType.GRAY);
	}

	public BoatDataState(IDomainModel domainModel, DefaultBoatType defaultBoatType) {
		reducingModulo360 = new DataComponent<>("boat_reducing_mod_360", domainModel, false);
		enteringBoat = new DataComponent<>("boat_entering", domainModel, defaultEnteringBoat(defaultBoatType));
		boatAngle = new DataComponent<>("boat_angle", domainModel, defaultBoatAngle(defaultBoatType));
		boatState = new DataComponent<>("boat_state", domainModel, defaultBoatState(defaultBoatType));
	}

	private static boolean defaultEnteringBoat(DefaultBoatType defaultBoatType) {
		return defaultBoatType == DefaultBoatType.BLUE;
	}

	private static Float defaultBoatAngle(DefaultBoatType defaultBoatType) {
		return defaultBoatType == DefaultBoatType.GREEN ? 0f : null;
	}

	private static BoatState defaultBoatState(DefaultBoatType defaultBoatType) {
		switch (defaultBoatType) {
			case GREEN:
				return BoatState.VALID;
			case BLUE:
				return BoatState.MEASURING;
			default:
				return BoatState.NONE;
		}
	}

	/**
	 * Changes what a reset returns to. A boat that is still in the old default state follows the change.
	 */
	public void setDefaultBoatType(DefaultBoatType defaultBoatType) {
		boolean wasReset = enteringBoat.isReset() && reducingModulo360.isReset() && boatAngle.isReset() && boatState.isReset();
		enteringBoat.setDefaultValue(defaultEnteringBoat(defaultBoatType));
		boatAngle.setDefaultValue(defaultBoatAngle(defaultBoatType));
		boatState.setDefaultValue(defaultBoatState(defaultBoatType));
		if (wasReset)
			reset();
	}

	/**
	 * Whether the boat measurement can leave the current state again.
	 */
	public boolean isConsistent() {
		BoatState state = boatState.get();
		boolean valid = state == BoatState.VALID;
		boolean measuring = state == BoatState.MEASURING || state == BoatState.ERROR;
		return valid == (boatAngle.get() != null) && enteringBoat.get() == measuring && (!reducingModulo360.get() || valid);
	}

	public void reset() {
		enteringBoat.reset();
		reducingModulo360.reset();
		boatAngle.reset();
		boatState.reset();
	}

	@Override
	public IDataComponent<Boolean> enteringBoat() {
		return enteringBoat;
	}

	@Override
	public IDataComponent<Boolean> reducingModulo360() {
		return reducingModulo360;
	}

	@Override
	public IDataComponent<Float> boatAngle() {
		return boatAngle;
	}

	@Override
	public IDataComponent<BoatState> boatState() {
		return boatState;
	}

}
