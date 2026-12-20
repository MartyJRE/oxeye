package ninjabrainbot.model.statistics;

import ninjabrainbot.model.datastate.statistics.DiscretizedDensity;
import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertTrue;

class DiscretizedDensityTests {

	@Test
	void addDensity_intervalEndingJustBeforeBinBoundary_doesNotAddNegativeDensity() {
		DiscretizedDensity density = new DiscretizedDensity(0, 2.0 * Math.PI);
		density.reset(48);
		// One ulp below the lower boundary of bin 27, which still rounds into bin 27
		density.addDensity(0, 3.534291735288517, 1.0);

		assertTrue(density.getDensity(3.6) >= 0, "Density was " + density.getDensity(3.6));
	}

}
