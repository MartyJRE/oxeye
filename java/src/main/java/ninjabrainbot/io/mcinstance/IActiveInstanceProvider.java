package ninjabrainbot.io.mcinstance;

import ninjabrainbot.event.IObservable;
import ninjabrainbot.event.ISubscribable;
import ninjabrainbot.io.gameview.WindowHeight;

public interface IActiveInstanceProvider {

	IObservable<MinecraftInstance> activeMinecraftInstance();

	IObservable<IMinecraftWorldFile> activeMinecraftWorld();

	ISubscribable<IMinecraftWorldFile> whenActiveMinecraftWorldModified();

	boolean supportsReadingActiveMinecraftWorld();

	/**
	 * Height of the window of the active instance, null if there is none or it cannot be read. Can be slow.
	 */
	default WindowHeight readGameWindowHeight() {
		return null;
	}

}
