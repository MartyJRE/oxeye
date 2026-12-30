package ninjabrainbot.io.mcinstance;

import java.util.Arrays;
import java.util.Collections;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

public class MinecraftDirectoryResolverTests {

	private static MinecraftDirectoryResolver withExistingDirectory(String directory) {
		return new MinecraftDirectoryResolver(directory::equals);
	}

	private static String fromJvmArguments(String jvmArguments, String existingDirectory) {
		return withExistingDirectory(existingDirectory).fromJcmdOutput(Arrays.asList("12345:", "VM Arguments:", "jvm_args: " + jvmArguments));
	}

	@Test
	void bothJavaExecutablesCountAsMinecraft() {
		assertTrue(MinecraftDirectoryResolver.isMinecraftWindow("Minecraft 1.16.1", "C:\\jdk\\bin\\javaw.exe"));
		assertTrue(MinecraftDirectoryResolver.isMinecraftWindow("Minecraft* 1.16.1", "C:\\Program Files\\Java\\bin\\java.exe"));
		assertTrue(MinecraftDirectoryResolver.isMinecraftWindow("Minecraft 1.16.1", "C:\\jdk\\bin\\JAVAW.EXE"));
		assertFalse(MinecraftDirectoryResolver.isMinecraftWindow("Minecraft 1.16.1", "C:\\jdk\\bin\\notjava.exe"));
		assertFalse(MinecraftDirectoryResolver.isMinecraftWindow("Notepad", "C:\\jdk\\bin\\javaw.exe"));
		assertFalse(MinecraftDirectoryResolver.isMinecraftWindow("Minecraft 1.16.1", ""));
	}

	@Test
	void commandLinesAreSplitLikeWindowsDoes() {
		String commandLine = "\"C:\\Program Files\\Java\\bin\\javaw.exe\" -Xmx2G \"-Djava.library.path=C:/Users/Jan Nov\u00e1k/instances/RSG - 1.16.1/natives\" -Dq=a\\\"b \"C:\\dir\\\\\" \"\" last";
		assertEquals(Arrays.asList(
				"C:\\Program Files\\Java\\bin\\javaw.exe",
				"-Xmx2G",
				"-Djava.library.path=C:/Users/Jan Nov\u00e1k/instances/RSG - 1.16.1/natives",
				"-Dq=a\"b",
				"C:\\dir\\",
				"",
				"last"
		), MinecraftDirectoryResolver.splitCommandLine(commandLine));
		assertEquals(Collections.emptyList(), MinecraftDirectoryResolver.splitCommandLine("  "));
	}

	@Test
	void commandLineOfPrism() {
		String commandLine = "javaw.exe \"-Djava.library.path=C:/Prism/instances/MCSR Ranked/natives\" -cp x Entry";
		assertEquals("C:/Prism/instances/MCSR Ranked/minecraft", withExistingDirectory("C:/Prism/instances/MCSR Ranked/minecraft").fromCommandLine(commandLine));
		assertEquals("C:/Prism/instances/MCSR Ranked/.minecraft", withExistingDirectory("C:/Prism/instances/MCSR Ranked/.minecraft").fromCommandLine(commandLine));
	}

	@Test
	void commandLineOfVanillaLauncher() {
		String commandLine = "javaw.exe -Djava.library.path=C:\\mc\\.minecraft\\bin\\abc Main --gameDir D:\\runs --accessToken x";
		assertEquals("D:\\runs", withExistingDirectory("D:\\runs").fromCommandLine(commandLine));
		assertEquals("C:\\mc\\.minecraft", withExistingDirectory("").fromCommandLine(commandLine));
		assertNull(withExistingDirectory("").fromCommandLine("javaw.exe @args.txt"));
		assertNull(withExistingDirectory("").fromCommandLine("javaw.exe --gameDir"));
	}

	@Test
	void jcmdOutputWithDotMinecraft() {
		assertEquals("C:\\Users\\me\\AppData\\Roaming\\.minecraft", fromJvmArguments("-Xmx2G -Djava.library.path=C:\\Users\\me\\AppData\\Roaming\\.minecraft\\versions\\1.16.1\\natives -Dfoo=bar", ""));
	}

	@Test
	void jcmdOutputWithNativesDirectory() {
		assertEquals("C:\\MultiMC\\RSG\\minecraft", fromJvmArguments("-Djava.library.path=C:\\MultiMC\\RSG\\natives", "C:\\MultiMC\\RSG\\minecraft"));
		assertEquals("C:\\MultiMC\\RSG\\.minecraft", fromJvmArguments("-Djava.library.path=C:\\MultiMC\\RSG\\natives", ""));
		assertNull(fromJvmArguments("-Xmx1G", ""));
		assertNull(fromJvmArguments("-Djava.library.path=C:\\x\\libs", ""));
	}

	@Test
	void jcmdOutputWithDashInInstanceName() {
		String expected = "D:\\Prism\\instances\\RSG - 1.16.1\\minecraft";
		assertEquals(expected, fromJvmArguments("-Xmx2G -Djava.library.path=D:\\Prism\\instances\\RSG - 1.16.1\\natives -Dfoo=bar", expected));
		assertEquals("D:\\Prism\\A - B\\.minecraft", fromJvmArguments("-Djava.library.path=D:\\Prism\\A - B\\natives", ""));
	}

	@Test
	void onlyTheLastNativesInThePathIsReplaced() {
		String expected = "D:\\natives-test\\RSG\\minecraft";
		assertEquals(expected, fromJvmArguments("-Djava.library.path=D:\\natives-test\\RSG\\natives -Xmx1G", expected));
	}

}
