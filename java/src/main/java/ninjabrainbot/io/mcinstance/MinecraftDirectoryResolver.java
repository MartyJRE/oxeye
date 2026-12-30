package ninjabrainbot.io.mcinstance;

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.Predicate;

/**
 * Finds the game directory of a Minecraft process on Windows from its command line.
 */
public class MinecraftDirectoryResolver {

	private static final String LIBRARY_PATH_FLAG = "-Djava.library.path=";
	private static final String NATIVES = "natives";
	private static final String DOT_MINECRAFT = ".minecraft";
	private static final String[] NEXT_OPTION_PREFIXES = { " -D", " -X", " -cp ", " -classpath ", " -jar ", " --" };

	private final Predicate<String> isDirectory;

	public MinecraftDirectoryResolver() {
		this(path -> new File(path).isDirectory());
	}

	MinecraftDirectoryResolver(Predicate<String> isDirectory) {
		this.isDirectory = isDirectory;
	}

	/**
	 * The process is java.exe instead of javaw.exe when a launcher such as Prism shows the console window.
	 */
	public static boolean isMinecraftWindow(String windowTitle, String executablePath) {
		if (!windowTitle.startsWith("Minecraft"))
			return false;

		String executableName = executablePath.substring(Math.max(executablePath.lastIndexOf('\\'), executablePath.lastIndexOf('/')) + 1).toLowerCase(Locale.ROOT);
		return executableName.equals("javaw.exe") || executableName.equals("java.exe");
	}

	public String fromCommandLine(String commandLine) {
		List<String> arguments = splitCommandLine(commandLine);

		// Vanilla launcher, other launchers pass the game arguments over stdin
		int gameDirIndex = arguments.indexOf("--gameDir");
		if (gameDirIndex != -1 && gameDirIndex + 1 < arguments.size()) {
			String gameDirectory = arguments.get(gameDirIndex + 1);
			if (isDirectory.test(gameDirectory))
				return gameDirectory;
		}

		for (String argument : arguments) {
			if (argument.startsWith(LIBRARY_PATH_FLAG))
				return fromLibraryPath(argument.substring(LIBRARY_PATH_FLAG.length()).replaceAll("[/\\\\]+$", ""));
		}
		return null;
	}

	public String fromJcmdOutput(Iterable<String> outputLines) {
		for (String line : outputLines) {
			if (!line.startsWith("jvm_args"))
				continue;
			int flagIndex = line.indexOf(LIBRARY_PATH_FLAG);
			if (flagIndex == -1)
				continue;
			return fromLibraryPath(cutBeforeNextOption(line.substring(flagIndex + LIBRARY_PATH_FLAG.length())));
		}
		return null;
	}

	/**
	 * Cutting at the next " -" is not enough, instance names such as "RSG - 1.16.1" contain it.
	 */
	private static String cutBeforeNextOption(String arguments) {
		int end = arguments.length();
		for (String prefix : NEXT_OPTION_PREFIXES) {
			int index = arguments.indexOf(prefix);
			if (index != -1)
				end = Math.min(end, index);
		}
		return arguments.substring(0, end).trim();
	}

	private String fromLibraryPath(String libraryPath) {
		int dotMinecraftIndex = libraryPath.lastIndexOf(DOT_MINECRAFT);
		if (dotMinecraftIndex != -1)
			return libraryPath.substring(0, dotMinecraftIndex + DOT_MINECRAFT.length());

		if (!libraryPath.endsWith(NATIVES))
			return null;

		String instanceDirectory = libraryPath.substring(0, libraryPath.length() - NATIVES.length());
		String dotMinecraftDirectory = instanceDirectory + DOT_MINECRAFT;
		String minecraftDirectory = instanceDirectory + "minecraft";
		if (!isDirectory.test(dotMinecraftDirectory) && isDirectory.test(minecraftDirectory))
			return minecraftDirectory;
		return dotMinecraftDirectory;
	}

	/**
	 * Splits a command line like CommandLineToArgvW.
	 */
	static List<String> splitCommandLine(String commandLine) {
		List<String> arguments = new ArrayList<>();
		int i = 0;
		while (true) {
			while (i < commandLine.length() && isSeparator(commandLine.charAt(i)))
				i++;
			if (i >= commandLine.length())
				return arguments;

			StringBuilder argument = new StringBuilder();
			boolean quoted = false;
			while (i < commandLine.length() && (quoted || !isSeparator(commandLine.charAt(i)))) {
				int backslashes = 0;
				while (i < commandLine.length() && commandLine.charAt(i) == '\\') {
					backslashes++;
					i++;
				}
				boolean beforeQuote = i < commandLine.length() && commandLine.charAt(i) == '"';
				// Backslashes only escape when they precede a quote, paths keep theirs
				for (int j = 0; j < (beforeQuote ? backslashes / 2 : backslashes); j++)
					argument.append('\\');
				if (beforeQuote) {
					if (backslashes % 2 == 1)
						argument.append('"');
					else
						quoted = !quoted;
					i++;
				} else if (backslashes == 0) {
					argument.append(commandLine.charAt(i));
					i++;
				}
			}
			arguments.add(argument.toString());
		}
	}

	private static boolean isSeparator(char c) {
		return c == ' ' || c == '\t';
	}

}
