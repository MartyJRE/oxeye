package ninjabrainbot.golden;

import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;

import ninjabrainbot.golden.GoldenJson.Obj;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.common.IOverworldRay;
import ninjabrainbot.model.datastate.divine.DivineContext;
import ninjabrainbot.model.datastate.statistics.ApproximatedDensity;
import ninjabrainbot.model.datastate.statistics.ApproximatedPrior;
import ninjabrainbot.model.datastate.statistics.IPrior;
import ninjabrainbot.model.datastate.statistics.Prior;
import ninjabrainbot.model.datastate.statistics.RayApproximatedPrior;
import ninjabrainbot.model.datastate.stronghold.Chunk;
import ninjabrainbot.model.datastate.stronghold.Ring;
import ninjabrainbot.model.datastate.stronghold.RingIterator;
import ninjabrainbot.model.datastate.stronghold.StrongholdConstants;
import ninjabrainbot.util.Coords;
import ninjabrainbot.util.TestUtils;

import static ninjabrainbot.golden.GoldenCommon.*;

public class PriorFixtures {

	public static void export(Path dir, double scale) throws IOException {
		Random r = new Random(2001);
		List<Object> ray = GoldenJson.arr();
		double[][] fixed = { { 8, 8, 0 }, { 0, -5000, 25 }, { 1000, -1000, 45 }, { -150, -10, 20 }, { 0.5, 0.5, 90 }, { 0.5, 0.5, -90 }, { 0.5, 0.5, 180 },
				{ 100000, 100000, -135 }, { 100000, 100000, 45 }, { -30000, 12000, 70 }, { 5000, 0, 90 }, { 9000, 9000, -135 }, { 0, 0, 0 }, { 24000, -300, 87 } };
		int rayCount = (int) (260 * scale);
		for (int i = 0; i < rayCount; i++) {
			double x, z, angle;
			if (i < fixed.length) {
				x = fixed[i][0];
				z = fixed[i][1];
				angle = fixed[i][2];
			} else {
				double rad = r.nextDouble() < 0.8 ? r.nextDouble() * 3000 : r.nextDouble() * 40000;
				double phi = r.nextDouble() * 2 * Math.PI;
				x = round2(rad * StrictMath.cos(phi));
				z = round2(rad * StrictMath.sin(phi));
				angle = r.nextDouble() < 0.3 ? new double[] { 0, 90, -90, 180, 45, -45, 135, -135 }[r.nextInt(8)] : round2(r.nextDouble() * 360 - 180);
				if (r.nextDouble() < 0.5)
					angle = round2(yawTo(x, z, (r.nextDouble() - 0.5) * 2000, (r.nextDouble() - 0.5) * 2000));
			}
			double tolDeg = new double[] { 1.0, 3.0, 0.03, 10.0, 30.0 }[r.nextInt(5)];
			McVersion v = r.nextBoolean() ? McVersion.PRE_119 : McVersion.POST_119;
			Integer fossil = r.nextDouble() < 0.25 ? r.nextInt(16) : null;
			DivineContext div = divine(fossil);
			double tol = tolDeg / 180.0 * Math.PI;
			IOverworldRay ray0 = TestUtils.createRay(x, z, angle);
			RayApproximatedPrior prior = new RayApproximatedPrior(ray0, tol, div, v);
			Obj o = GoldenJson.obj().put("id", "ray_" + i).put("x", x).put("z", z).put("angle_deg", angle).put("tolerance_deg", tolDeg)
					.put("tolerance_rad", tol).put("mc_version", v.name()).put("fossil_x", fossil);
			o.putAll(summarize(prior.getChunks(), 30));
			ray.add(o);
		}
		GoldenJson.write(dir.resolve("prior_ray.json"), GoldenJson.obj().put("seed", 2001).put("scenarios", ray));

		List<Object> grid = GoldenJson.arr();
		int gridCount = (int) (60 * scale);
		for (int i = 0; i < gridCount; i++) {
			boolean exact = i % 2 == 0;
			int radius = i < 4 ? new int[] { 5, 12, 40, 80 }[i] : 5 + r.nextInt(70);
			Ring ring = Ring.get(r.nextInt(3));
			double rad = ring.innerRadius + r.nextDouble() * (ring.outerRadius - ring.innerRadius);
			double phi = r.nextDouble() * 2 * Math.PI;
			int cx = (int) Math.round(rad * StrictMath.cos(phi));
			int cz = (int) Math.round(rad * StrictMath.sin(phi));
			if (r.nextDouble() < 0.2) {
				cx = 0;
				cz = 0;
			}
			Integer fossil = r.nextDouble() < 0.3 ? r.nextInt(16) : null;
			DivineContext div = divine(fossil);
			IPrior prior = exact ? new Prior(cx, cz, radius, div) : new ApproximatedPrior(cx, cz, radius, div);
			Obj o = GoldenJson.obj().put("id", (exact ? "exact_" : "approx_") + i).put("kind", exact ? "Prior" : "ApproximatedPrior")
					.put("center_x", cx).put("center_z", cz).put("radius", radius).put("fossil_x", fossil);
			Map<Long, Double> byPos = new HashMap<>();
			for (Chunk c : prior.getChunks())
				byPos.put(((long) c.x << 32) ^ (c.z & 0xffffffffL), c.weight);
			List<Object> probes = GoldenJson.arr();
			for (int k = 0; k < 12; k++) {
				int px = cx + r.nextInt(2 * radius + 1) - radius;
				int pz = cz + r.nextInt(2 * radius + 1) - radius;
				Double w = byPos.get(((long) px << 32) ^ (pz & 0xffffffffL));
				probes.add(GoldenJson.arr(px, pz, w));
			}
			o.put("probes", probes);
			o.putAll(summarize(prior.getChunks(), 20));
			grid.add(o);
		}
		GoldenJson.write(dir.resolve("prior_grid.json"), GoldenJson.obj().put("seed", 2001).put("scenarios", grid));
	}

	static Obj summarize(Iterable<Chunk> chunks, int topN) {
		List<Chunk> list = new ArrayList<>();
		double sum = 0;
		int nonZero = 0;
		for (Chunk c : chunks) {
			list.add(c);
			sum += c.weight;
			if (c.weight != 0)
				nonZero++;
		}
		Obj o = GoldenJson.obj().put("num_chunks", list.size()).put("num_nonzero", nonZero).put("weight_sum", sum);
		List<Object> first = GoldenJson.arr();
		List<Object> last = GoldenJson.arr();
		for (int i = 0; i < Math.min(3, list.size()); i++) {
			Chunk a = list.get(i);
			Chunk b = list.get(list.size() - 1 - i);
			first.add(GoldenJson.arr(a.x, a.z, a.weight));
			last.add(GoldenJson.arr(b.x, b.z, b.weight));
		}
		o.put("first_in_iteration_order", first).put("last_in_iteration_order", last);
		List<Chunk> sorted = new ArrayList<>(list);
		sorted.sort((a, b) -> {
			int c = Double.compare(b.weight, a.weight);
			if (c != 0)
				return c;
			c = Integer.compare(a.x, b.x);
			return c != 0 ? c : Integer.compare(a.z, b.z);
		});
		List<Object> top = GoldenJson.arr();
		for (int i = 0; i < Math.min(topN, sorted.size()); i++)
			top.add(GoldenJson.arr(sorted.get(i).x, sorted.get(i).z, sorted.get(i).weight));
		o.put("top", top);
		return o;
	}

	public static void exportConstants(Path dir) throws IOException {
		Obj root = GoldenJson.obj();
		root.put("snapping_radius", StrongholdConstants.snappingRadius).put("dist_param", StrongholdConstants.distParam)
				.put("num_strongholds", StrongholdConstants.numStrongholds).put("num_rings", StrongholdConstants.numRings)
				.put("max_chunk", StrongholdConstants.maxChunk)
				.put("stronghold_chunk_coord_pre119", StrongholdConstants.getStrongholdChunkCoord(McVersion.PRE_119))
				.put("stronghold_chunk_coord_post119", StrongholdConstants.getStrongholdChunkCoord(McVersion.POST_119));
		List<Object> rings = GoldenJson.arr();
		for (Ring ring : new RingIterator())
			rings.add(GoldenJson.obj().put("ring", ring.ring).put("num_strongholds", ring.numStrongholds).put("inner_radius", ring.innerRadius)
					.put("outer_radius", ring.outerRadius).put("inner_radius_post_snapping", ring.innerRadiusPostSnapping)
					.put("outer_radius_post_snapping", ring.outerRadiusPostSnapping).put("center_radius", ring.centerRadius()));
		root.put("rings", rings);

		Random r = new Random(2002);
		List<Object> maxDist = GoldenJson.arr();
		for (int i = 0; i < 150; i++) {
			double rad = i < 100 ? r.nextDouble() * 30000 : r.nextDouble() * 1e6;
			double phi = r.nextDouble() * 2 * Math.PI;
			double x = i == 0 ? 0 : rad * StrictMath.cos(phi);
			double z = i == 0 ? 0 : rad * StrictMath.sin(phi);
			maxDist.add(GoldenJson.arr(x, z, StrongholdConstants.getMaxDistance(x, z)));
		}
		root.put("max_distance", maxDist);

		List<Object> density = GoldenJson.arr();
		for (int i = 0; i < 400; i++) {
			double cx = (r.nextDouble() - 0.5) * 3300, cz = (r.nextDouble() - 0.5) * 3300;
			if (i % 10 == 0) {
				cx = (r.nextDouble() - 0.5) * 100;
				cz = (r.nextDouble() - 0.5) * 100;
			}
			density.add(GoldenJson.arr(cx, cz, ApproximatedDensity.density(cx, cz)));
		}
		for (double cx : new double[] { 0, 1, 1511.9, 1512, 1530, 1600, 5000 })
			density.add(GoldenJson.arr(cx, 0.0, ApproximatedDensity.density(cx, 0)));
		root.put("approximated_density", density);

		List<Object> cumulative = GoldenJson.arr();
		for (double rr : new double[] { -5, 0, 0.5, 1, 100, 1511, 1512, 1530, 3000 })
			cumulative.add(GoldenJson.arr(rr, ApproximatedDensity.cumulativePolar(rr)));
		for (int i = 0; i < 200; i++) {
			double rr = r.nextDouble() * 1600;
			cumulative.add(GoldenJson.arr(rr, ApproximatedDensity.cumulativePolar(rr)));
		}
		root.put("cumulative_polar", cumulative);

		List<Object> divine = GoldenJson.arr();
		for (int f = 0; f < 16; f++) {
			DivineContext d = divine(f);
			List<Object> dens = GoldenJson.arr();
			for (int k = -5; k < 64; k++) {
				double phi = k * 2 * Math.PI / 64.0 + 0.0123;
				dens.add(GoldenJson.arr(phi, d.getDensityAtAngleBeforeSnapping(phi)));
			}
			List<Object> closest = GoldenJson.arr();
			for (int k = 0; k < 20; k++) {
				double x = (r.nextDouble() - 0.5) * 3000, z = (r.nextDouble() - 0.5) * 3000;
				double rr = 500 + r.nextDouble() * 500;
				ninjabrainbot.model.datastate.blind.BlindPosition p = d.getClosestCoords(x, z, rr);
				closest.add(GoldenJson.arr(x, z, rr, p.x, p.z));
			}
			ninjabrainbot.model.datastate.divine.DivineResult res = new ninjabrainbot.model.datastate.divine.DivineResult(d.getFossil());
			List<Object> safe = GoldenJson.arr(), highroll = GoldenJson.arr();
			for (int i = 0; i < res.safe.length; i++) {
				safe.add(GoldenJson.arr(res.safe[i].x, res.safe[i].z));
				highroll.add(GoldenJson.arr(res.highroll[i].x, res.highroll[i].z));
			}
			divine.add(GoldenJson.obj().put("fossil_x", f).put("relative_density", d.relativeDensity()).put("angular_density", dens)
					.put("closest_coords", closest).put("safe", safe).put("highroll", highroll));
		}
		DivineContext none = divine(null);
		root.put("divine_none_relative_density", none.relativeDensity());
		root.put("divine_none_density_at_1", none.getDensityAtAngleBeforeSnapping(1.0));
		root.put("divine", divine);
		root.put("coords_helper", GoldenJson.arr(Coords.getPhi(1, 2), Coords.getX(3, 0.5), Coords.getZ(3, 0.5)));
		GoldenJson.write(dir.resolve("constants.json"), root);
	}

}
