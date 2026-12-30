package ninjabrainbot.model.environmentstate;

public class StandardDeviationSettings {

	public final double std;
	public final double altStd;
	public final double manualStd;
	public final double boatStd;
	/** For throws measured zoomed in, null if they are treated as any other. */
	public final Double zoomedStd;

	public StandardDeviationSettings(double std, double altStd, double manualStd, double boatStd) {
		this(std, altStd, manualStd, boatStd, null);
	}

	public StandardDeviationSettings(double std, double altStd, double manualStd, double boatStd, Double zoomedStd) {
		this.std = std;
		this.altStd = altStd;
		this.manualStd = manualStd;
		this.boatStd = boatStd;
		this.zoomedStd = zoomedStd;
	}

}
