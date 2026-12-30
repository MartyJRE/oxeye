package ninjabrainbot.io;

import java.awt.datatransfer.Clipboard;
import java.awt.datatransfer.DataFlavor;
import java.awt.datatransfer.StringSelection;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;

import ninjabrainbot.event.Subscription;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.io.preferences.UnsavedPreferences;
import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.Test;

public class ClipboardReaderTests {

	private final NinjabrainBotPreferences preferences = new NinjabrainBotPreferences(new UnsavedPreferences());
	private final FakeClipboard clipboard = new FakeClipboard();
	private Long changeCount = null;
	private final ClipboardReader clipboardReader = new ClipboardReader(preferences, clipboard, () -> changeCount);
	private final List<String> received = new ArrayList<>();

	private void copy(String text) {
		clipboard.setContents(new StringSelection(text), null);
	}

	@Test
	void failingSubscriberDoesNotStopLaterReads() {
		clipboardReader.clipboardText().subscribe(text -> {
			if (text.equals("bad"))
				throw new IllegalStateException("Subscriber failed");
			received.add(text);
		});
		copy("bad");
		clipboardReader.poll();
		copy("good");
		clipboardReader.poll();
		Assertions.assertEquals(Collections.singletonList("good"), received);
	}

	@Test
	void unexpectedClipboardErrorDoesNotStopLaterReads() {
		clipboardReader.clipboardText().subscribe(received::add);
		copy("text");
		clipboard.error = new NullPointerException();
		clipboardReader.poll();
		clipboard.error = null;
		clipboardReader.poll();
		Assertions.assertEquals(Collections.singletonList("text"), received);
	}

	@Test
	void subscribersCanChangeWhileBeingNotified() {
		clipboardReader.clipboardText().subscribe(received::add);
		Subscription[] subscription = new Subscription[1];
		subscription[0] = clipboardReader.clipboardText().subscribe(__ -> {
			subscription[0].dispose();
			clipboardReader.clipboardText().subscribe(___ -> {
			});
		});
		clipboardReader.clipboardText().subscribe(received::add);
		copy("text");
		clipboardReader.poll();
		Assertions.assertEquals(Arrays.asList("text", "text"), received);
	}

	@Test
	void clipboardIsOnlyOpenedWhenItHasChanged() {
		changeCount = 1L;
		clipboardReader.clipboardText().subscribe(received::add);
		copy("a");
		clipboardReader.poll();
		clipboardReader.poll();
		Assertions.assertEquals(1, clipboard.reads);

		copy("b");
		changeCount = 2L;
		clipboard.error = new IllegalStateException("cannot open system clipboard");
		clipboardReader.poll();
		clipboard.error = null;
		clipboardReader.poll();
		clipboardReader.poll();
		Assertions.assertEquals(3, clipboard.reads, "A busy clipboard should be read again");
		Assertions.assertEquals(Arrays.asList("a", "b"), received);
	}

	@Test
	void textThatArrivesAfterTheChangeWasCountedIsRead() {
		clipboardReader.clipboardText().subscribe(received::add);
		changeCount = 1L;
		clipboardReader.poll();
		copy("a");
		clipboardReader.poll();
		Assertions.assertEquals(Collections.singletonList("a"), received);
	}

	@Test
	void contentThatIsNotTextIsNotReadForever() {
		changeCount = 1L;
		for (int i = 0; i < 100; i++)
			clipboardReader.poll();
		Assertions.assertTrue(clipboard.reads < 10);
	}

	@Test
	void copyThatIsCountedTwiceIsReadOnce() {
		clipboardReader.clipboardText().subscribe(received::add);
		changeCount = 1L;
		copy("a");
		clipboardReader.poll();
		changeCount = 2L;
		clipboardReader.poll();
		Assertions.assertEquals(Collections.singletonList("a"), received);
	}

	@Test
	void sameTextCopiedAgainIsReadAgain() {
		clipboardReader.minMillisBetweenSameText = 0;
		clipboardReader.clipboardText().subscribe(received::add);
		changeCount = 1L;
		copy("a");
		clipboardReader.poll();
		clipboardReader.poll();
		changeCount = 2L;
		clipboardReader.poll();
		Assertions.assertEquals(Arrays.asList("a", "a"), received);
	}

	@Test
	void alternativeReaderReadsOncePerRequest() {
		preferences.altClipboardReader.set(true);
		clipboardReader.clipboardText().subscribe(received::add);
		copy("a");
		clipboardReader.poll();
		Assertions.assertEquals(0, clipboard.reads);
		clipboardReader.forceRead();
		clipboard.error = new IllegalStateException("cannot open system clipboard");
		clipboardReader.poll();
		clipboard.error = null;
		clipboardReader.poll();
		clipboardReader.poll();
		Assertions.assertEquals(2, clipboard.reads);
		Assertions.assertEquals(Collections.singletonList("a"), received);
	}

	private static class FakeClipboard extends Clipboard {

		RuntimeException error;
		int reads = 0;

		FakeClipboard() {
			super("test");
		}

		@Override
		public Object getData(DataFlavor flavor) throws java.awt.datatransfer.UnsupportedFlavorException, IOException {
			reads++;
			if (error != null)
				throw error;
			return super.getData(flavor);
		}
	}

}
