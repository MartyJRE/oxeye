package ninjabrainbot.model.input;

import ninjabrainbot.model.datastate.common.StructureInformation;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.ThrowTrust;

public interface IButtonInputHandler {

	void onResetButtonPressed();

	void onUndoButtonPressed();

	void onRedoButtonPressed();

	void onRemoveFossilButtonPressed();

	void onRemoveThrowButtonPressed(IEnderEyeThrow throwToRemove);

	void onThrowTrustToggled(IEnderEyeThrow eyeThrow, ThrowTrust trust);

	void onRemoveAllAdvancementsStructureButtonPressed(StructureInformation structureInformation);

}
