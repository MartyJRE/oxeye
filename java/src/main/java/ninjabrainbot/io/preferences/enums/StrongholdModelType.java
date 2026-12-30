package ninjabrainbot.io.preferences.enums;

import ninjabrainbot.io.preferences.IMultipleChoicePreferenceDataType;
import ninjabrainbot.util.I18n;

public enum StrongholdModelType implements IMultipleChoicePreferenceDataType {

	/** The model of Ninjabrain Bot 1.5.2. */
	CLASSIC(I18n.get("settings.stronghold_model.classic")),
	/** Sets throws that disagree with the others aside. */
	ROBUST(I18n.get("settings.stronghold_model.robust"));

	final String name;

	StrongholdModelType(String name) {
		this.name = name;
	}

	@Override
	public String choiceName() {
		return name;
	}
}
