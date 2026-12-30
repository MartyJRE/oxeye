package ninjabrainbot.model.actions.endereye;

import ninjabrainbot.model.actions.IAction;
import ninjabrainbot.model.datastate.IDataState;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.ThrowTrust;

/**
 * Switches a throw between the given override and none.
 */
public class ToggleThrowTrustAction implements IAction {

	private final IDataState dataState;
	private final IEnderEyeThrow eyeThrow;
	private final ThrowTrust trust;

	public ToggleThrowTrustAction(IDataState dataState, IEnderEyeThrow eyeThrow, ThrowTrust trust) {
		this.dataState = dataState;
		this.eyeThrow = eyeThrow;
		this.trust = trust;
	}

	@Override
	public void execute() {
		if (dataState.locked().get())
			return;

		for (IEnderEyeThrow t : dataState.getThrowList()) {
			if (t == eyeThrow) {
				dataState.getThrowList().replace(t, t.withTrust(t.trust() == trust ? ThrowTrust.AUTO : trust));
				return;
			}
		}
	}

}
