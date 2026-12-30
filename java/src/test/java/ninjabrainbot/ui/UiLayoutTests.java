package ninjabrainbot.ui;

import java.awt.GraphicsEnvironment;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.stream.Collectors;

import ninjabrainbot.io.LanguageResources;
import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Test;

/**
 * Checks every window in every language and size, see target/ui-screenshots for how they look.
 */
public class UiLayoutTests {

	private static final int TIMEOUT_MILLIS = 3 * 60 * 1000;

	@Test
	void nothingIsCutOffInAnyLanguage() throws Exception {
		Assumptions.assumeFalse(GraphicsEnvironment.isHeadless());
		ExecutorService executorService = Executors.newFixedThreadPool(Math.max(1, Math.min(4, Runtime.getRuntime().availableProcessors() / 2)));
		List<Future<List<String>>> checks = new ArrayList<>();
		for (Locale locale : LanguageResources.getSupportedLocales())
			checks.add(executorService.submit(() -> check(locale.toLanguageTag())));

		List<String> problems = new ArrayList<>();
		for (Future<List<String>> check : checks)
			problems.addAll(check.get());
		executorService.shutdown();
		// The fonts for these languages come from the system, so the widths are not the same everywhere
		List<String> systemFontProblems = problems.stream().filter(problem -> problem.matches("PROBLEM (ja|ko|zh).*")).collect(Collectors.toList());
		systemFontProblems.forEach(System.out::println);
		problems.removeAll(systemFontProblems);
		Assertions.assertEquals("", String.join("\n", problems));
	}

	private static List<String> check(String language) throws IOException {
		ProcessBuilder processBuilder = new ProcessBuilder(System.getProperty("java.home") + "/bin/java", "-Dninjabrainbot.language=" + language, UiCheck.class.getName(), "target/ui-screenshots");
		processBuilder.environment().put("CLASSPATH", System.getProperty("surefire.test.class.path", System.getProperty("java.class.path")));
		Process process = processBuilder.redirectErrorStream(true).start();
		Thread timeout = new Thread(() -> {
			try {
				Thread.sleep(TIMEOUT_MILLIS);
				process.destroyForcibly();
			} catch (InterruptedException ignored) {
			}
		});
		timeout.setDaemon(true);
		timeout.start();
		List<String> output = new ArrayList<>();
		try (BufferedReader reader = new BufferedReader(new InputStreamReader(process.getInputStream()))) {
			String line;
			while ((line = reader.readLine()) != null)
				output.add(line);
		}
		timeout.interrupt();
		if (output.stream().noneMatch(line -> line.startsWith("CHECKED")))
			return output;
		output.removeIf(line -> !line.startsWith("PROBLEM"));
		return output;
	}

}
