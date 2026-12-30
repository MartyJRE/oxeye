package ninjabrainbot.model.datastate.endereye;

public class F3CData {

	public final double x, y, z, horizontalAngle, verticalAngle;
	public final MCDimension dimension;

	private F3CData(double x, double y, double z, double horizontalAngle, double verticalAngle, MCDimension dimension) {
		this.x = x;
		this.y = y;
		this.z = z;
		this.horizontalAngle = horizontalAngle;
		this.verticalAngle = verticalAngle;
		this.dimension = dimension;
	}

	public static F3CData tryParseF3CString(String string) {
		if (!(string.startsWith("/execute in "))) {
			return null;
		}
		String[] substrings = string.split(" ");
		if (substrings.length != 11)
			return null;
		try {
			String world = substrings[2];
			MCDimension dimension = getMCDimension(world);

			double x = Double.parseDouble(substrings[6]);
			double y = Double.parseDouble(substrings[7]);
			double z = Double.parseDouble(substrings[8]);
			double horizontalAngle = Double.parseDouble(substrings[9]);
			double verticalAngle = Double.parseDouble(substrings[10]);
			if (!Double.isFinite(x) || !Double.isFinite(y) || !Double.isFinite(z) || !Double.isFinite(horizontalAngle) || !Double.isFinite(verticalAngle))
				return null;
			return new F3CData(x, y, z, horizontalAngle, verticalAngle, dimension);
		} catch (NullPointerException | NumberFormatException e) {
			return null;
		}
	}

	private static MCDimension getMCDimension(String world) {
		// Servers name them e.g. survival_nether and survival_the_end
		if (world.endsWith("_nether"))
			return MCDimension.NETHER;
		if (world.endsWith("the_end") || world.endsWith("_end"))
			return MCDimension.END;
		// Custom worlds are in the minecraft namespace, others are dimensions of mods
		boolean isCustomWorld = world.startsWith("minecraft:") && world.indexOf(':', "minecraft:".length()) == -1;
		return world.endsWith("overworld") || isCustomWorld ? MCDimension.OVERWORLD : null;
	}

}
