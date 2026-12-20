package ninjabrainbot.model.divine;

import ninjabrainbot.model.datastate.common.DetachedDomainModel;
import ninjabrainbot.model.datastate.divine.DivineContext;
import ninjabrainbot.model.datastate.divine.Fossil;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

import static org.junit.jupiter.api.Assertions.assertEquals;

class DivineContextTests {

	@ParameterizedTest
	@ValueSource(doubles = { 0.3, 1.0, 2.5, 4.0, 6.0 })
	void densityAtAngle_isPeriodic(double phi) {
		DivineContext divineContext = new DivineContext(new DetachedDomainModel());
		divineContext.fossil.set(new Fossil(5));

		double density = divineContext.getDensityAtAngleBeforeSnapping(phi);
		assertEquals(density, divineContext.getDensityAtAngleBeforeSnapping(phi + 2.0 * Math.PI));
		assertEquals(density, divineContext.getDensityAtAngleBeforeSnapping(phi + 4.0 * Math.PI));
		assertEquals(density, divineContext.getDensityAtAngleBeforeSnapping(phi - 2.0 * Math.PI));
	}

	@ParameterizedTest
	@ValueSource(doubles = { 2.0 * Math.PI, -1e-17 })
	void densityAtAngle_wrapsToZero(double phi) {
		DivineContext divineContext = new DivineContext(new DetachedDomainModel());
		divineContext.fossil.set(new Fossil(5));

		assertEquals(divineContext.getDensityAtAngleBeforeSnapping(0), divineContext.getDensityAtAngleBeforeSnapping(phi));
	}

}
