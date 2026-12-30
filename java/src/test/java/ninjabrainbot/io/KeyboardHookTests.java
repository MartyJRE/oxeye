package ninjabrainbot.io;

import java.awt.Robot;
import java.awt.event.KeyEvent;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

import com.github.kwhat.jnativehook.GlobalScreen;
import com.github.kwhat.jnativehook.keyboard.NativeKeyEvent;
import com.github.kwhat.jnativehook.keyboard.NativeKeyListener;
import org.junit.jupiter.api.Assertions;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledOnOs;
import org.junit.jupiter.api.condition.OS;

public class KeyboardHookTests {

	@Test
	@EnabledOnOs(OS.WINDOWS)
	void reinstalledHookStillReceivesKeys() throws Exception {
		GlobalScreen.registerNativeHook();
		try {
			for (int i = 0; i < 3; i++) {
				KeyboardHookWatchdog.reinstallHook();
				CountDownLatch keyPressed = new CountDownLatch(1);
				NativeKeyListener listener = new NativeKeyListener() {
					@Override
					public void nativeKeyPressed(NativeKeyEvent nativeKeyEvent) {
						keyPressed.countDown();
					}
				};
				GlobalScreen.addNativeKeyListener(listener);
				Robot robot = new Robot();
				robot.keyPress(KeyEvent.VK_SHIFT);
				robot.keyRelease(KeyEvent.VK_SHIFT);
				Assertions.assertTrue(keyPressed.await(5, TimeUnit.SECONDS));
				GlobalScreen.removeNativeKeyListener(listener);
			}
		} finally {
			GlobalScreen.unregisterNativeHook();
		}
	}

}
