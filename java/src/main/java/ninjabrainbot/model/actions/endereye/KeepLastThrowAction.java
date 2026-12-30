package ninjabrainbot.model.actions.endereye;

import java.util.Collections;

import ninjabrainbot.event.ArrayListImplementingReadOnlyList;
import ninjabrainbot.model.actions.IAction;
import ninjabrainbot.model.datastate.IDataState;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.domainmodel.IListComponent;

/**
 * Removes all throws except the last one.
 */
public class KeepLastThrowAction implements IAction {

	private final IDataState dataState;

	public KeepLastThrowAction(IDataState dataState) {
		this.dataState = dataState;
	}

	@Override
	public void execute() {
		IListComponent<IEnderEyeThrow> throwList = dataState.getThrowList();
		if (dataState.locked().get() || throwList.size() < 2)
			return;

		throwList.set(new ArrayListImplementingReadOnlyList<>(Collections.singletonList(throwList.get(throwList.size() - 1))));
	}

}
