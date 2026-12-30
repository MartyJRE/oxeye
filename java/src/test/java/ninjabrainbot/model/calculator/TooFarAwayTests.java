package ninjabrainbot.model.calculator;

import ninjabrainbot.event.ObservableList;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.calculator.Calculator;
import ninjabrainbot.model.datastate.calculator.ICalculatorResult;
import ninjabrainbot.model.datastate.divine.DivineContext;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.domainmodel.DomainModel;
import ninjabrainbot.model.environmentstate.CalculatorSettings;
import ninjabrainbot.model.environmentstate.StandardDeviationSettings;
import ninjabrainbot.event.ObservableField;
import ninjabrainbot.util.TestEnderEyeThrow;
import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

public class TooFarAwayTests {

	private static ICalculatorResult triangulate(double sigma, IEnderEyeThrow... eyeThrows) {
		CalculatorSettings settings = new CalculatorSettings(true, McVersion.PRE_119);
		Calculator calculator = new Calculator(settings, new StandardDeviationSettings(sigma, sigma, sigma, sigma));
		ObservableList<IEnderEyeThrow> throwList = new ObservableList<>();
		for (IEnderEyeThrow eyeThrow : eyeThrows)
			throwList.add(eyeThrow);
		return calculator.triangulate(throwList.get(), new ObservableField<>(null), new DivineContext(new DomainModel()));
	}

	private static double angleTo(double x, double z, double targetX, double targetZ) {
		return -Math.toDegrees(Math.atan2(targetX - x, targetZ - z));
	}

	/** Aimed at the stronghold in chunk (100, 60) */
	private static IEnderEyeThrow aimed(double x, double z, double error, double sigma) {
		return new TestEnderEyeThrow(x, z, angleTo(x, z, 1608, 968) + error, sigma);
	}

	private static void assertTooFar(ICalculatorResult result) {
		assertFalse(result.success());
		assertTrue(result.isFirstThrowTooFarAway());
	}

	@Test
	void farOutsideTheRings() {
		double angle = angleTo(200000, 10000, 0, 0);
		assertTooFar(triangulate(0.1, new TestEnderEyeThrow(200000, 10000, angle, 0.1)));
		for (double sigma : new double[] { 0.0046, 0.01, 0.1 })
			assertTooFar(triangulate(sigma, new TestEnderEyeThrow(200000, 10000, angle + 180, sigma)));
	}

	@Test
	void onlyStrongholdsBeyondTheClosestOneInTheDirectionOfTheThrow() {
		assertTooFar(triangulate(0.01, new TestEnderEyeThrow(2000, 0, 90, 0.01)));
	}

	@Test
	void misreadThrowIsNotTooFar() {
		ICalculatorResult result = triangulate(0.01, aimed(300, 200, 1.5, 0.01), aimed(500, -100, 0.004, 0.01), aimed(100, 500, -0.003, 0.01));
		assertFalse(result.success());
		assertFalse(result.isFirstThrowTooFarAway());
	}

	@Test
	void successfulResultIsNotTooFar() {
		ICalculatorResult result = triangulate(0.01, aimed(300, 200, 0.004, 0.01), aimed(500, -100, -0.003, 0.01));
		assertTrue(result.success());
		assertFalse(result.isFirstThrowTooFarAway());
	}

}
