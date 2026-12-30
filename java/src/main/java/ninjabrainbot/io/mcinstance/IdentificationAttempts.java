package ninjabrainbot.io.mcinstance;

import java.util.Objects;

/**
 * Decides when the foreground window should be examined. A game can get focus before its window has a title or its files
 * are in place, so a window that is not recognized is examined again, but not forever since it can start other processes.
 */
public class IdentificationAttempts {

	static final int MAX_ATTEMPTS = 10;

	private int processId = -1;
	private String windowTitle;
	private boolean identified = false;
	private int attempts = 0;

	public boolean shouldIdentify(int processId, String windowTitle) {
		boolean sameProcess = this.processId == processId;
		if (sameProcess && identified)
			return false;

		if (!sameProcess || !Objects.equals(this.windowTitle, windowTitle)) {
			this.processId = processId;
			this.windowTitle = windowTitle;
			identified = false;
			attempts = 0;
		}
		if (attempts >= MAX_ATTEMPTS)
			return false;
		attempts++;
		return true;
	}

	public void setIdentified() {
		identified = true;
	}

}
