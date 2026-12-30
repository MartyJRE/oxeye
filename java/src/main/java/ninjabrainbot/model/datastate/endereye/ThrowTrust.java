package ninjabrainbot.model.datastate.endereye;

/**
 * The player's override of how the calculator treats a throw.
 */
public enum ThrowTrust {
	/** The robust model may set the throw aside. */
	AUTO,
	/** Never treated as mismeasured. */
	TRUSTED,
	/** Left out of the calculation. */
	IGNORED
}
