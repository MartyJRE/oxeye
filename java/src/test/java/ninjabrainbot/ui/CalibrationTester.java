package ninjabrainbot.ui;

import java.util.Random;

import ninjabrainbot.gui.frames.CalibrationWizardDialog;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.integrationtests.IntegrationTestBuilder;
import ninjabrainbot.model.calibration.CalibrationHistory;
import ninjabrainbot.model.calibration.CalibrationWizard;
import ninjabrainbot.model.datastate.calibrator.ICommandTyper;
import ninjabrainbot.model.datastate.common.DetailedPlayerPosition;
import ninjabrainbot.model.datastate.endereye.MCDimension;
import ninjabrainbot.util.FakeGameViewProvider;

/**
 * Plays through the guided calibration, by measuring from wherever the player is teleported to.
 */
class CalibrationTester implements ICommandTyper {

	private static final double STRONGHOLD_X = 92 * 16 + 8;
	private static final double STRONGHOLD_Z = -13 * 16 + 8;

	final CalibrationWizardDialog dialog;
	private final StyleManager styleManager;
	private final IntegrationTestBuilder builder;
	private double x;
	private double z;

	CalibrationTester(StyleManager styleManager, IntegrationTestBuilder builder, FakeGameViewProvider gameViewProvider) {
		this.styleManager = styleManager;
		this.builder = builder;
		dialog = new CalibrationWizardDialog(styleManager, builder.preferences, builder.createCalibratorFactory(this, gameViewProvider, new CalibrationHistory(null)), builder.actionExecutor, null);
		dialog.addNotify();
		show();
	}

	CalibrationWizard wizard() {
		return dialog.getWizard();
	}

	void show() {
		dialog.update();
		styleManager.init();
	}

	/**
	 * With an offset to one side, a mismeasured throw, and a rejected one at the end.
	 */
	void measure(int numberOfThrows) {
		Random random = new Random(3);
		press(0, 0, 0);
		for (int i = 0; i < numberOfThrows; i++)
			press(x, z, getAngleToStronghold() + 0.02 + (i == 20 ? 0.5 : 0.03 * random.nextGaussian()));
		press(x + 0.4, z, getAngleToStronghold());
	}

	private double getAngleToStronghold() {
		return -Math.toDegrees(Math.atan2(STRONGHOLD_X - x, STRONGHOLD_Z - z));
	}

	private void press(double x, double z, double angle) {
		builder.inputCalibrationPosition(new DetailedPlayerPosition(x, 251, z, angle, -31.2, MCDimension.OVERWORLD));
	}

	@Override
	public void pressEnter() {
	}

	@Override
	public void releaseC() {
	}

	@Override
	public void typeCommand(String command) {
		String[] words = command.split(" ");
		if (!words[0].equals("tp"))
			return;
		x = Double.parseDouble(words[2]);
		z = Double.parseDouble(words[4]);
	}

}
