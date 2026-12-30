package ninjabrainbot.ui;

import java.awt.Component;
import java.awt.Container;
import java.awt.Graphics2D;
import java.awt.Toolkit;
import java.awt.Window;
import java.awt.geom.AffineTransform;
import java.awt.image.BufferedImage;
import java.io.File;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.Consumer;

import javax.imageio.ImageIO;
import javax.swing.AbstractButton;
import javax.swing.JFrame;
import javax.swing.RootPaneContainer;
import javax.swing.SwingUtilities;

import ninjabrainbot.diagnostics.DebugReport;
import ninjabrainbot.event.ObservableField;
import ninjabrainbot.gui.frames.NinjabrainBotFrame;
import ninjabrainbot.gui.frames.OptionsFrame;
import ninjabrainbot.gui.style.SizePreference;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.gui.style.theme.Theme;
import ninjabrainbot.integrationtests.IntegrationTestBuilder;
import ninjabrainbot.io.KeyboardListener;
import ninjabrainbot.io.gameview.GameView;
import ninjabrainbot.io.preferences.enums.AngleAdjustmentType;
import ninjabrainbot.io.preferences.enums.MainViewType;
import ninjabrainbot.io.preferences.enums.SizeSetting;
import ninjabrainbot.model.datastate.endereye.ThrowTrust;
import ninjabrainbot.model.information.InformationMessageList;
import ninjabrainbot.model.input.ButtonInputHandler;
import ninjabrainbot.util.FakeGameViewProvider;
import ninjabrainbot.util.FakeUpdateChecker;
import ninjabrainbot.util.I18n;
import ninjabrainbot.util.Logger;
import ninjabrainbot.util.MockedInstanceProvider;

/**
 * Opens the real windows off-screen in one language, checks their layout and saves screenshots. The language is fixed when the
 * application starts, so every language is checked by its own process: -Dninjabrainbot.language=cs-CZ
 */
public class UiCheck {

	private static final String THROW_1 = "/execute in minecraft:overworld run tp @s 1477.68 70.00 -211.29 -103.76 -31.31";
	private static final String THROW_2 = "/execute in minecraft:overworld run tp @s 1478.10 70.00 -209.18 -103.92 -31.64";

	private final File screenshotDirectory;
	private final List<String> problems = new ArrayList<>();

	private UiCheck(File screenshotDirectory) {
		this.screenshotDirectory = screenshotDirectory;
	}

	public static void main(String[] args) throws Exception {
		System.setProperty("apple.awt.UIElement", "true");
		Logger.enabled = false;
		// The hotkey settings are only shown with a keyboard hook
		KeyboardListener.registered = true;
		UiCheck uiCheck = new UiCheck(new File(args[0]));
		SwingUtilities.invokeAndWait(uiCheck::checkAll);
		uiCheck.problems.forEach(problem -> System.out.println("PROBLEM " + problem));
		System.out.println("CHECKED " + I18n.LANGUAGE.toLanguageTag());
		System.exit(0);
	}

	private void checkAll() {
		Locale.setDefault(Locale.US);
		Theme.loadThemes(new IntegrationTestBuilder().preferences);
		for (SizeSetting size : SizeSetting.values()) {
			checkSettings(size);
			checkCalibration(size);
			checkMainWindow(size, "idle", builder -> {
			});
			checkMainWindow(size, "basic", builder -> {
				builder.setClipboard(THROW_1);
				builder.setClipboard(THROW_2);
			});
			checkMainWindow(size, "detailed", builder -> {
				builder.preferences.view.set(MainViewType.DETAILED);
				builder.preferences.showAngleUpdates.set(true);
				builder.preferences.showAngleErrors.set(true);
				builder.setClipboard(THROW_1);
				builder.setClipboard(THROW_2);
			});
			checkMainWindow(size, "ignored, trusted and suspected throws", builder -> {
				builder.withRobustModel();
				builder.preferences.sigma.set(0.03f);
				builder.preferences.view.set(MainViewType.DETAILED);
				builder.preferences.showAngleErrors.set(true);
				builder.preferences.angleAdjustmentType.set(AngleAdjustmentType.TALL);
				builder.setClipboard("/execute in minecraft:overworld run tp @s -106.70 70.00 -186.21 140.83 -31.50");
				builder.setClipboard("/execute in minecraft:overworld run tp @s -63.05 70.00 -173.85 138.08 -31.50");
				builder.setClipboard("/execute in minecraft:overworld run tp @s -9.01 70.00 -191.00 136.56 -31.50");
				builder.setClipboard("/execute in minecraft:overworld run tp @s 40.00 70.00 -191.00 135.55 -31.50");
				builder.inputSubpixelCorrections(-3);
				builder.setClipboard("/execute in minecraft:overworld run tp @s 60.00 70.00 -191.00 20.00 -31.50");
				builder.toggleThrowTrust(3, ThrowTrust.TRUSTED);
				builder.toggleThrowTrust(4, ThrowTrust.IGNORED);
			});
			checkMainWindow(size, "too far", builder -> builder.setClipboard("/execute in minecraft:overworld run tp @s 200000.00 70.00 10000.00 0.00 -31.31"));
			checkMainWindow(size, "blind", builder -> builder.setClipboard("/execute in minecraft:the_nether run tp @s 200.00 70.00 -10.00 0.00 0.00"));
			checkMainWindow(size, "all advancements", builder -> {
				builder.withAllAdvancementsSettings();
				builder.setClipboard(THROW_1);
				builder.enterNewWorld();
				builder.enterEnd();
			});
		}
	}

	private static StyleManager createStyleManager(IntegrationTestBuilder builder, SizeSetting size) {
		builder.preferences.size.set(size);
		return new StyleManager(Theme.get(1), SizePreference.get(size));
	}

	private void checkSettings(SizeSetting size) {
		IntegrationTestBuilder builder = new IntegrationTestBuilder();
		builder.preferences.language.set(I18n.LANGUAGE.toLanguageTag());
		builder.preferences.usePreciseAngle.set(true);
		builder.preferences.useAltStd.set(true);
		StyleManager styleManager = createStyleManager(builder, size);
		MockedInstanceProvider instanceProvider = new MockedInstanceProvider();
		OptionsFrame frame = new OptionsFrame(styleManager, builder.preferences, builder.createCalibratorFactory(), instanceProvider, builder.actionExecutor, new DebugReport(builder.preferences, builder.dataState, instanceProvider, new FakeGameViewProvider()), new ObservableField<>(I18n.get("settings.api_port_unavailable", 52533, "Address already in use")));
		frame.addNotify();
		styleManager.init();
		checkTabs(frame, frame.getContentPane(), size + " settings");
		frame.dispose();
	}

	private void checkCalibration(SizeSetting size) {
		IntegrationTestBuilder builder = new IntegrationTestBuilder();
		builder.preferences.useAltStd.set(true);
		builder.preferences.angleAdjustmentType.set(AngleAdjustmentType.TALL);
		StyleManager styleManager = createStyleManager(builder, size);
		FakeGameViewProvider gameViewProvider = new FakeGameViewProvider(new GameView(1440.0, true, 70.0, 0.5, "key.keyboard.slash"), 1440.0);
		CalibrationTester tester = new CalibrationTester(styleManager, builder, gameViewProvider);
		String context = size + " calibration ";
		checkWindow(tester.dialog, context + "method");
		tester.wizard().goToChecklist();
		tester.show();
		checkWindow(tester.dialog, context + "checklist");
		builder.preferences.angleAdjustmentType.set(AngleAdjustmentType.SUBPIXEL);
		tester.show();
		checkWindow(tester.dialog, context + "checklist with errors");
		builder.preferences.angleAdjustmentType.set(AngleAdjustmentType.TALL);
		tester.wizard().startMeasuring();
		tester.show();
		checkWindow(tester.dialog, context + "measure start");
		tester.measure(30);
		tester.show();
		checkWindow(tester.dialog, context + "measure");
		tester.wizard().goToReview();
		tester.show();
		checkWindow(tester.dialog, context + "review");
		tester.dialog.dispose();
	}

	private void checkTabs(JFrame frame, Container container, String context) {
		List<AbstractButton> tabs = new ArrayList<>();
		collectTabs(container, tabs);
		for (AbstractButton tab : tabs) {
			tab.doClick(0);
			checkWindow(frame, context + " " + tab.getText());
			List<AbstractButton> innerTabs = new ArrayList<>();
			collectTabs(container, innerTabs);
			innerTabs.removeAll(tabs);
			for (AbstractButton innerTab : innerTabs) {
				innerTab.doClick(0);
				checkWindow(frame, context + " " + tab.getText() + " " + innerTab.getText());
			}
		}
	}

	private static void collectTabs(Container container, List<AbstractButton> tabs) {
		for (Component child : container.getComponents()) {
			if (!child.isVisible())
				continue;
			if (child.getClass().getSimpleName().equals("TabButton"))
				tabs.add((AbstractButton) child);
			else if (child instanceof Container)
				collectTabs((Container) child, tabs);
		}
	}

	private void checkMainWindow(SizeSetting size, String name, Consumer<IntegrationTestBuilder> input) {
		IntegrationTestBuilder builder = new IntegrationTestBuilder();
		builder.preferences.language.set(I18n.LANGUAGE.toLanguageTag());
		StyleManager styleManager = createStyleManager(builder, size);
		input.accept(builder);
		InformationMessageList messages = builder.createInformationMessageList();
		NinjabrainBotFrame frame = new NinjabrainBotFrame(styleManager, builder.preferences, new FakeUpdateChecker(), builder.dataState, new ButtonInputHandler(builder.domainModel, builder.dataState, builder.actionExecutor), messages);
		frame.addNotify();
		styleManager.init();
		checkWindow(frame, size + " " + name);
		frame.dispose();
	}

	private <T extends Window & RootPaneContainer> void checkWindow(T frame, String context) {
		// Preferred sizes depend on the actual ones, as when the window is shown
		for (int i = 0; i < 5; i++) {
			invalidateAll(frame);
			frame.validate();
		}
		problems.addAll(LayoutInspector.inspect(I18n.LANGUAGE.toLanguageTag() + " " + context, frame.getContentPane()));
		// Text is measured for the scale of the screen, and looks cut off when it is painted at another one
		AffineTransform screenScale = frame.getGraphicsConfiguration().getDefaultTransform();
		BufferedImage image = new BufferedImage((int) (frame.getWidth() * screenScale.getScaleX()), (int) (frame.getHeight() * screenScale.getScaleY()), BufferedImage.TYPE_INT_ARGB);
		Graphics2D graphics = image.createGraphics();
		graphics.transform(screenScale);
		Object desktopHints = Toolkit.getDefaultToolkit().getDesktopProperty("awt.font.desktophints");
		if (desktopHints instanceof Map)
			graphics.addRenderingHints((Map<?, ?>) desktopHints);
		frame.getContentPane().paint(graphics);
		try {
			File file = new File(screenshotDirectory, I18n.LANGUAGE.toLanguageTag() + "/" + context.replaceAll("[\\\\/:*?\"<>|]", "_") + ".png");
			file.getParentFile().mkdirs();
			ImageIO.write(image, "png", file);
		} catch (IOException e) {
			throw new RuntimeException(e);
		}
	}

	private static void invalidateAll(Container container) {
		container.invalidate();
		for (Component child : container.getComponents()) {
			if (child instanceof Container)
				invalidateAll((Container) child);
		}
	}

}
