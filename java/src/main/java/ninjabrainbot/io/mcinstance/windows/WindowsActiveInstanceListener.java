package ninjabrainbot.io.mcinstance.windows;

import java.io.IOException;
import java.util.HashMap;

import com.sun.jna.Native;
import com.sun.jna.platform.WindowUtils;
import com.sun.jna.platform.win32.User32;
import com.sun.jna.platform.win32.WinDef.HWND;
import com.sun.jna.ptr.IntByReference;
import ninjabrainbot.diagnostics.Heartbeat;
import ninjabrainbot.event.IObservable;
import ninjabrainbot.event.ISubscribable;
import ninjabrainbot.event.ObservableField;
import ninjabrainbot.io.gameview.WindowHeight;
import ninjabrainbot.io.mcinstance.IActiveInstanceProvider;
import ninjabrainbot.io.mcinstance.IMinecraftWorldFile;
import ninjabrainbot.io.mcinstance.IdentificationAttempts;
import ninjabrainbot.io.mcinstance.MinecraftDirectoryResolver;
import ninjabrainbot.io.mcinstance.MinecraftInstance;
import ninjabrainbot.io.mcinstance.SavesReader;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.util.Logger;

public class WindowsActiveInstanceListener implements IActiveInstanceProvider, Runnable {

	private final IdentificationAttempts identificationAttempts = new IdentificationAttempts();

	private int lastJcmdProcessId = -1;

	private volatile HWND gameWindowHandle;

	private final HashMap<String, MinecraftInstance> minecraftInstances;
	private final ObservableField<MinecraftInstance> activeMinecraftInstance;

	private final SavesReader savesReader;
	private final MinecraftDirectoryResolver minecraftDirectoryResolver = new MinecraftDirectoryResolver();

	public WindowsActiveInstanceListener() throws IOException {
		minecraftInstances = new HashMap<>();
		activeMinecraftInstance = new ObservableField<MinecraftInstance>(null);

		savesReader = new SavesReader(activeMinecraftInstance);

		Thread activeInstanceListenerThread = new Thread(this, "Active instance listener");
		activeInstanceListenerThread.start();
	}

	@Override
	public void run() {
		while (true) {
			try {
				Heartbeat.INSTANCE_POLL.beat();
				savesReader.pollEvents();
				pollForegroundWindow();
			} catch (RuntimeException | LinkageError e) {
				Logger.log("Failed to poll the active Minecraft instance", e);
			}
			try {
				Thread.sleep(500);
			} catch (InterruptedException e) {
				e.printStackTrace();
			}
		}
	}

	@Override
	public IObservable<MinecraftInstance> activeMinecraftInstance() {
		return activeMinecraftInstance;
	}

	@Override
	public IObservable<IMinecraftWorldFile> activeMinecraftWorld() {
		return savesReader.activeMinecraftWorld();
	}

	@Override
	public ISubscribable<IMinecraftWorldFile> whenActiveMinecraftWorldModified() {
		return savesReader.whenActiveMinecraftWorldModified();
	}

	@Override
	public boolean supportsReadingActiveMinecraftWorld() {
		return true;
	}

	@Override
	public WindowHeight readGameWindowHeight() {
		HWND windowHandle = gameWindowHandle;
		return windowHandle == null ? null : WindowSize.readClientHeight(windowHandle);
	}

	private void pollForegroundWindow() {
		HWND foregroundWindowHandle = User32.INSTANCE.GetForegroundWindow();
		if (foregroundWindowHandle == null)
			return;

		int processId = getWindowProcessId(foregroundWindowHandle);
		String windowTitle = getWindowTitle(foregroundWindowHandle);
		if (!identificationAttempts.shouldIdentify(processId, windowTitle))
			return;

		if (!isWindowMinecraft(foregroundWindowHandle, windowTitle))
			return;

		String minecraftDirectory = getMinecraftDirectoryFromProcessId(processId);
		if (minecraftDirectory == null) {
			Logger.log("Cannot find the game directory of the Minecraft window '" + windowTitle + "'");
			return;
		}
		identificationAttempts.setIdentified();
		Logger.log("Minecraft instance: " + minecraftDirectory);

		if (!minecraftInstances.containsKey(minecraftDirectory))
			minecraftInstances.put(minecraftDirectory, new MinecraftInstance(minecraftDirectory));

		MinecraftInstance minecraftInstance = minecraftInstances.get(minecraftDirectory);
		if (minecraftInstance.getMcVersion() == null)
			minecraftInstance.setMcVersion(GetMinecraftVersion(windowTitle));

		gameWindowHandle = foregroundWindowHandle;
		activeMinecraftInstance.set(minecraftInstance);
	}

	private String getWindowTitle(HWND windowHandle) {
		char[] windowTitle = new char[1024 * 2];
		User32.INSTANCE.GetWindowText(windowHandle, windowTitle, 1024);
		return Native.toString(windowTitle);
	}

	private boolean isWindowMinecraft(HWND windowHandle, String windowTitle) {
		// Other windows can belong to processes that cannot be queried
		return windowTitle.startsWith("Minecraft") && MinecraftDirectoryResolver.isMinecraftWindow(windowTitle, WindowUtils.getProcessFilePath(windowHandle));
	}

	private int getWindowProcessId(HWND windowHandle) {
		final IntByReference pid = new IntByReference();
		User32.INSTANCE.GetWindowThreadProcessId(windowHandle, pid);
		return pid.getValue();
	}

	private String getMinecraftDirectoryFromProcessId(int pid) {
		String commandLine = ProcessCommandLine.read(pid);
		String minecraftDirectory = commandLine == null ? null : minecraftDirectoryResolver.fromCommandLine(commandLine);
		if (minecraftDirectory != null)
			return minecraftDirectory;
		// Slow, so it is only tried once for each process
		if (pid == lastJcmdProcessId)
			return null;
		lastJcmdProcessId = pid;
		return minecraftDirectoryResolver.fromJcmdOutput(ProcessCommandLine.readJcmdOutput(pid));
	}

	private McVersion GetMinecraftVersion(String windowTitle) {
		String[] titleWords = windowTitle.split(" ");
		if (titleWords.length <= 1)
			return null;

		return McVersion.fromVersionString(titleWords[1]);
	}

}
