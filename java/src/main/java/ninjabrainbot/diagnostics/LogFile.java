package ninjabrainbot.diagnostics;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStreamWriter;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.time.LocalDateTime;
import java.time.format.DateTimeFormatter;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;

/**
 * Keeps the latest log lines in memory for the debug report, and all of them in a file that is replaced when it gets large.
 */
public class LogFile {

	private static final int MAX_LINES_IN_MEMORY = 1500;
	private static final long MAX_FILE_BYTES = 2 * 1024 * 1024;
	private static final DateTimeFormatter TIME_FORMAT = DateTimeFormatter.ofPattern("MM-dd HH:mm:ss.SSS");

	private final Deque<String> recentLines = new ArrayDeque<>();
	private final File file;
	private Writer writer;
	private long fileSize;

	/**
	 * @param file can be null, to only keep the lines in memory
	 */
	public LogFile(File file) {
		this.file = file;
		if (file != null)
			openFile();
	}

	private void openFile() {
		try {
			Files.createDirectories(file.getParentFile().toPath());
			if (file.length() > MAX_FILE_BYTES)
				Files.move(file.toPath(), new File(file.getPath() + ".old").toPath(), StandardCopyOption.REPLACE_EXISTING);
			fileSize = file.length();
			writer = new OutputStreamWriter(new FileOutputStream(file, true), StandardCharsets.UTF_8);
		} catch (IOException e) {
			writer = null;
			System.err.println("Cannot write to the log file: " + e);
		}
	}

	public synchronized void append(String message) {
		String line = LocalDateTime.now().format(TIME_FORMAT) + " [" + Thread.currentThread().getName() + "] " + Privacy.redact(message);
		recentLines.addLast(line);
		if (recentLines.size() > MAX_LINES_IN_MEMORY)
			recentLines.removeFirst();
		if (writer == null)
			return;
		try {
			writer.write(line + "\n");
			writer.flush();
			fileSize += line.length() + 1;
			if (fileSize > MAX_FILE_BYTES) {
				writer.close();
				openFile();
			}
		} catch (IOException e) {
			writer = null;
			System.err.println("Cannot write to the log file: " + e);
		}
	}

	public synchronized List<String> recentLines(int maxLines) {
		List<String> lines = new ArrayList<>(recentLines);
		return lines.subList(Math.max(0, lines.size() - maxLines), lines.size());
	}

	public File directory() {
		return file == null ? null : file.getParentFile();
	}

	public static String stackTrace(Throwable throwable) {
		StringWriter stringWriter = new StringWriter();
		throwable.printStackTrace(new PrintWriter(stringWriter));
		return stringWriter.toString().trim();
	}

}
