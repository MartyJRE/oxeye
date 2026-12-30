package ninjabrainbot.io.mcinstance.windows;

import com.sun.jna.platform.win32.Kernel32;
import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledOnOs;
import org.junit.jupiter.api.condition.OS;

@EnabledOnOs(OS.WINDOWS)
public class ProcessCommandLineTests {

	@Test
	void readsTheCommandLineOfARunningProcess() {
		String commandLine = ProcessCommandLine.read(Kernel32.INSTANCE.GetCurrentProcessId());
		Assertions.assertNotNull(commandLine);
		Assertions.assertTrue(commandLine.contains("java"));
		Assertions.assertTrue(commandLine.contains("surefire"));
	}

	@Test
	void unknownProcessHasNoCommandLine() {
		Assertions.assertNull(ProcessCommandLine.read(-4));
	}

}
