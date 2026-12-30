package ninjabrainbot.gui.themeeditor;

import ninjabrainbot.model.datastate.common.StructureInformation;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.ThrowTrust;
import ninjabrainbot.model.input.IButtonInputHandler;

public class PreviewButtonInputHandler implements IButtonInputHandler {

	@Override
	public void onResetButtonPressed() {
	}

	@Override
	public void onUndoButtonPressed() {
	}

	@Override
	public void onRedoButtonPressed() {
	}

	@Override
	public void onRemoveFossilButtonPressed() {
	}

	@Override
	public void onRemoveThrowButtonPressed(IEnderEyeThrow throwToRemove) {
	}

	@Override
	public void onRemoveAllAdvancementsStructureButtonPressed(StructureInformation structureInformation) {
	}

	@Override
	public void onThrowTrustToggled(IEnderEyeThrow eyeThrow, ThrowTrust trust) {
	}

}
