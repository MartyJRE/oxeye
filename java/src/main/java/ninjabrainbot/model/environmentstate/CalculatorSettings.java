package ninjabrainbot.model.environmentstate;

import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.io.preferences.enums.StrongholdModelType;

public class CalculatorSettings {

	public final int numberOfReturnedPredictions;
	public final boolean useAdvancedStatistics;
	public final McVersion mcVersion;
	public final StrongholdModelType strongholdModel;

	public CalculatorSettings() {
		numberOfReturnedPredictions = 5;
		useAdvancedStatistics = true;
		mcVersion = McVersion.PRE_119;
		strongholdModel = StrongholdModelType.CLASSIC;
	}

	public CalculatorSettings(boolean useAdvancedStatistics, McVersion mcVersion) {
		this(useAdvancedStatistics, mcVersion, StrongholdModelType.CLASSIC);
	}

	public CalculatorSettings(boolean useAdvancedStatistics, McVersion mcVersion, StrongholdModelType strongholdModel) {
		numberOfReturnedPredictions = 5;
		this.useAdvancedStatistics = useAdvancedStatistics;
		this.mcVersion = mcVersion;
		this.strongholdModel = strongholdModel;
	}

	public CalculatorSettings(NinjabrainBotPreferences preferences) {
		numberOfReturnedPredictions = 5;
		useAdvancedStatistics = preferences.useAdvStatistics.get();
		mcVersion = preferences.mcVersion.get();
		strongholdModel = preferences.strongholdModel.get();
	}

}
