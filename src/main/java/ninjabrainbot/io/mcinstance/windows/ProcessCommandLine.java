package ninjabrainbot.io.mcinstance.windows;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

import com.sun.jna.Memory;
import com.sun.jna.Native;
import com.sun.jna.Pointer;
import com.sun.jna.platform.win32.Kernel32;
import com.sun.jna.platform.win32.WinNT;
import com.sun.jna.ptr.IntByReference;
import com.sun.jna.win32.StdCallLibrary;
import ninjabrainbot.util.Logger;

/**
 * Never log the command line, it can contain the player's access token.
 */
class ProcessCommandLine {

	private static final int PROCESS_COMMAND_LINE_INFORMATION = 60;
	private static final int JCMD_TIMEOUT_SECONDS = 3;

	private interface NtDll extends StdCallLibrary {
		NtDll INSTANCE = Native.load("ntdll", NtDll.class);

		int NtQueryInformationProcess(WinNT.HANDLE process, int informationClass, Pointer information, int length, IntByReference returnLength);
	}

	/**
	 * Returns null if the command line cannot be read. Requires Windows 8.1 or later.
	 */
	static String read(int processId) {
		WinNT.HANDLE process = Kernel32.INSTANCE.OpenProcess(WinNT.PROCESS_QUERY_LIMITED_INFORMATION, false, processId);
		if (process == null)
			return null;
		try {
			IntByReference requiredLength = new IntByReference();
			NtDll.INSTANCE.NtQueryInformationProcess(process, PROCESS_COMMAND_LINE_INFORMATION, Pointer.NULL, 0, requiredLength);
			// The information is a UNICODE_STRING: two shorts, padding, and a pointer to the text
			if (requiredLength.getValue() < 2 * Native.POINTER_SIZE)
				return null;

			Memory information = new Memory(requiredLength.getValue());
			int status = NtDll.INSTANCE.NtQueryInformationProcess(process, PROCESS_COMMAND_LINE_INFORMATION, information, requiredLength.getValue(), requiredLength);
			if (status < 0)
				return null;

			int lengthInBytes = information.getShort(0) & 0xFFFF;
			Pointer text = information.getPointer(Native.POINTER_SIZE);
			return text == null ? null : new String(text.getCharArray(0, lengthInBytes / 2));
		} catch (LinkageError e) {
			Logger.log("Cannot read process command lines: " + e);
			return null;
		} finally {
			Kernel32.INSTANCE.CloseHandle(process);
		}
	}

	/**
	 * Requires a JDK. Attaching to a game that is loading can take very long, so this gives up after a few seconds.
	 */
	static List<String> readJcmdOutput(int processId) {
		Process process = null;
		try {
			process = new ProcessBuilder("jcmd", "" + processId, "VM.command_line").redirectErrorStream(true).start();
			InputStream output = process.getInputStream();
			FutureTask<List<String>> readOutput = new FutureTask<>(() -> readLines(output));
			Thread readerThread = new Thread(readOutput, "jcmd reader");
			readerThread.setDaemon(true);
			readerThread.start();
			return readOutput.get(JCMD_TIMEOUT_SECONDS, TimeUnit.SECONDS);
		} catch (IOException | ExecutionException | TimeoutException e) {
			Logger.log("Cannot get the game directory from jcmd: " + e);
		} catch (InterruptedException e) {
			Thread.currentThread().interrupt();
		} finally {
			if (process != null)
				process.destroy();
		}
		return new ArrayList<>();
	}

	private static List<String> readLines(InputStream inputStream) throws IOException {
		List<String> lines = new ArrayList<>();
		try (BufferedReader reader = new BufferedReader(new InputStreamReader(inputStream))) {
			String line;
			while ((line = reader.readLine()) != null)
				lines.add(line);
		}
		return lines;
	}

}
