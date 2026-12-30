package ninjabrainbot.model;

import ninjabrainbot.event.DisposeHandler;
import ninjabrainbot.event.IDisposable;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.enums.DefaultBoatType;
import ninjabrainbot.model.actions.ActionExecutor;
import ninjabrainbot.model.actions.IActionExecutor;
import ninjabrainbot.model.datastate.DataState;
import ninjabrainbot.model.datastate.IDataState;
import ninjabrainbot.model.domainmodel.DomainModel;
import ninjabrainbot.model.domainmodel.IDomainModel;
import ninjabrainbot.model.environmentstate.EnvironmentState;
import ninjabrainbot.model.environmentstate.IEnvironmentState;

public class ModelState implements IDisposable {

	public final IDomainModel domainModel;
	public final IActionExecutor actionExecutor;
	public final IEnvironmentState environmentState;
	public final IDataState dataState;

	private final DataState concreteDataState;
	private final NinjabrainBotPreferences preferences;

	private final DisposeHandler disposeHandler = new DisposeHandler();

	public ModelState(NinjabrainBotPreferences preferences) {
		this.preferences = preferences;
		DomainModel domainModel = disposeHandler.add(new DomainModel());
		this.domainModel = domainModel;
		actionExecutor = new ActionExecutor(domainModel);
		environmentState = disposeHandler.add(new EnvironmentState(domainModel, preferences));
		concreteDataState = disposeHandler.add(new DataState(domainModel, environmentState, preferences.defaultBoatType.get()));
		dataState = concreteDataState;
		domainModel.finishInitialization();
		disposeHandler.add(preferences.defaultBoatType.whenModified().subscribe(defaultBoatType ->
				onDefaultBoatTypeChanged(concreteDataState, defaultBoatType)));
	}

	private void onDefaultBoatTypeChanged(DataState dataState, DefaultBoatType defaultBoatType) {
		actionExecutor.executeImmediately(() -> dataState.setDefaultBoatType(defaultBoatType));
		// Undoing further would bring back a boat with the old default
		domainModel.applyWriteLock(domainModel::deleteHistory).run();
	}

	/**
	 * Should be called after the domain model has been restored from a save file.
	 */
	public void onStateRestored() {
		actionExecutor.executeImmediately(() -> concreteDataState.validateRestoredBoat(preferences.usePreciseAngle.get()));
	}

	@Override
	public void dispose() {
		disposeHandler.dispose();
	}
}
