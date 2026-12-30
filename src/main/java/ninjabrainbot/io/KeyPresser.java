package ninjabrainbot.io;

import java.awt.AWTException;
import java.awt.Robot;
import java.awt.Toolkit;
import java.awt.datatransfer.Clipboard;
import java.awt.datatransfer.StringSelection;
import java.awt.event.KeyEvent;
import java.util.Locale;

public class KeyPresser {

	Robot robot;
	final int CTRL_KEYCODE;

	public KeyPresser() throws AWTException {
		robot = new Robot();
		String osName = System.getProperty("os.name").toLowerCase(Locale.ROOT);
		if (osName.equals("mac os x")) {
			CTRL_KEYCODE = KeyEvent.VK_META;
		} else {
			CTRL_KEYCODE = KeyEvent.VK_CONTROL;
		}
	}

	public void paste(String s) throws InterruptedException {
		Clipboard clipboard = Toolkit.getDefaultToolkit().getSystemClipboard();
		StringSelection selection = new StringSelection(s);
		setClipboardContents(clipboard, selection);
		robot.keyPress(CTRL_KEYCODE);
		Thread.sleep(50);
		robot.keyPress(KeyEvent.VK_V);
		Thread.sleep(60);
		robot.keyRelease(CTRL_KEYCODE);
		Thread.sleep(50);
		robot.keyRelease(KeyEvent.VK_V);
	}

	/**
	 * Another program can have the clipboard open at any moment, so this tries for up to a second.
	 */
	private static void setClipboardContents(Clipboard clipboard, StringSelection selection) throws InterruptedException {
		for (int attempt = 0; ; attempt++) {
			try {
				clipboard.setContents(selection, null);
				return;
			} catch (IllegalStateException e) {
				if (attempt >= 20)
					throw e;
				Thread.sleep(50);
			}
		}
	}

	public void releaseC() {
		robot.keyRelease(KeyEvent.VK_C);
	}

	public void openCommand() {
		press(KeyEvent.VK_K);
	}

	public void enter() {
		press(KeyEvent.VK_ENTER);
	}

	public void press(int key) {
		robot.keyPress(key);
		robot.keyRelease(key);
	}

}
