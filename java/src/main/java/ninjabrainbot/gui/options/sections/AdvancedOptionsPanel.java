package ninjabrainbot.gui.options.sections;

import java.awt.Desktop;
import java.awt.GridLayout;
import java.awt.Toolkit;
import java.awt.datatransfer.StringSelection;
import java.io.IOException;
import java.util.function.Supplier;

import javax.swing.JButton;
import javax.swing.JFrame;
import javax.swing.JPanel;
import javax.swing.SwingUtilities;
import javax.swing.Timer;
import javax.swing.border.EmptyBorder;

import ninjabrainbot.diagnostics.DebugReport;
import ninjabrainbot.event.DisposeHandler;
import ninjabrainbot.gui.buttons.FlatButton;
import ninjabrainbot.gui.components.layout.StackPanel;
import ninjabrainbot.gui.components.preferences.CheckboxPanel;
import ninjabrainbot.gui.components.preferences.DoublePreferencePanel;
import ninjabrainbot.gui.components.preferences.FloatPreferencePanel;
import ninjabrainbot.gui.components.preferences.HotkeyPanel;
import ninjabrainbot.gui.frames.CalibrationDialog;
import ninjabrainbot.gui.frames.CalibrationWizardDialog;
import ninjabrainbot.gui.frames.OptionsFrame;
import ninjabrainbot.gui.frames.ThemedDialog;
import ninjabrainbot.gui.style.SizePreference;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.io.KeyboardListener;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.model.actions.IActionExecutor;
import ninjabrainbot.model.datastate.calibrator.ICalibratorFactory;
import ninjabrainbot.util.I18n;
import ninjabrainbot.util.Logger;

public class AdvancedOptionsPanel extends JPanel {

	private final StyleManager styleManager;
	private final NinjabrainBotPreferences preferences;
	private final ICalibratorFactory calibratorFactory;
	private final IActionExecutor actionExecutor;
	private final JFrame owner;

	private final FloatPreferencePanel sigmaAlt;
	private HotkeyPanel sigmaAltHotkey;

	public AdvancedOptionsPanel(StyleManager styleManager, NinjabrainBotPreferences preferences, ICalibratorFactory calibratorFactory, IActionExecutor actionExecutor, DebugReport debugReport, JFrame owner, DisposeHandler disposeHandler) {
		this.styleManager = styleManager;
		this.preferences = preferences;
		this.calibratorFactory = calibratorFactory;
		this.actionExecutor = actionExecutor;
		this.owner = owner;
		setOpaque(false);
		setLayout(new GridLayout(1, 2, 2 * OptionsFrame.PADDING, 0));
		setBorder(new EmptyBorder(2 * OptionsFrame.PADDING, 2 * OptionsFrame.PADDING, 2 * OptionsFrame.PADDING, 2 * OptionsFrame.PADDING));
		JPanel column1 = new StackPanel(2 * OptionsFrame.PADDING);
		JPanel column2 = new StackPanel(3 * OptionsFrame.PADDING);
		column1.setOpaque(false);
		column2.setOpaque(false);
		add(column1);
		add(column2);

		FloatPreferencePanel sigmaPanel = new FloatPreferencePanel(styleManager, I18n.get("settings.standard_deviation"), preferences.sigma);
		column1.add(sigmaPanel);
		JButton calibrateButton = new FlatButton(styleManager, I18n.get("settings.calibrate_standard_deviation")) {
			@Override
			public int getTextSize(SizePreference p) {
				return p.TEXT_SIZE_SMALL;
			}
		};
		calibrateButton.addActionListener(p -> openCalibration(() -> new CalibrationWizardDialog(styleManager, preferences, calibratorFactory, actionExecutor, owner)));
		calibrateButton.setAlignmentX(0.5f);
		column1.add(calibrateButton);

		FloatPreferencePanel sigmaManualPanel = new FloatPreferencePanel(styleManager, I18n.get("settings.standard_deviation_manual"), preferences.sigmaManual);
		column1.add(sigmaManualPanel);
		JButton manualCalibrateButton = new FlatButton(styleManager, I18n.get("settings.calibrate_standard_deviation_manual")) {
			@Override
			public int getTextSize(SizePreference p) {
				return p.TEXT_SIZE_SMALL;
			}
		};
		manualCalibrateButton.addActionListener(p -> openCalibration(() -> new CalibrationDialog(styleManager, preferences, calibratorFactory, actionExecutor, owner)));
		manualCalibrateButton.setAlignmentX(0.5f);
		column1.add(manualCalibrateButton);

		column1.add(new CheckboxPanel(styleManager, I18n.get("settings.enable_standard_deviation_toggle"), preferences.useAltStd));
		sigmaAlt = new FloatPreferencePanel(styleManager, I18n.get("settings.alt_standard_deviation"), preferences.sigmaAlt);
		sigmaAlt.setEnabled(preferences.useAltStd.get());
		column1.add(sigmaAlt);
		if (KeyboardListener.registered) {
			sigmaAltHotkey = new HotkeyPanel(styleManager, I18n.get("settings.alt_std_on_last_angle"), preferences.hotkeyAltStd);
			sigmaAltHotkey.setEnabled(preferences.useAltStd.get());
			column1.add(sigmaAltHotkey);
		}

		DoublePreferencePanel crosshairCorrection = new DoublePreferencePanel(styleManager, I18n.get("settings.crosshair_correction"), preferences.crosshairCorrection);
		column2.add(crosshairCorrection);
		column2.add(new CheckboxPanel(styleManager, I18n.get("settings.show_angle_errors"), preferences.showAngleErrors));
		column2.add(new CheckboxPanel(styleManager, I18n.get("settings.color_negative_coords"), preferences.colorCodeNegativeCoords));
		column2.add(new CheckboxPanel(styleManager, I18n.get("settings.use_advanced_stronghold_statistics"), preferences.useAdvStatistics));
		column2.add(new CheckboxPanel(styleManager, I18n.get("settings.use_alternative_clipboard_reader"), preferences.altClipboardReader));
		column2.add(new CheckboxPanel(styleManager, I18n.get("settings.save_state"), preferences.saveState));
		addDebugOptions(column2, debugReport);

		disposeHandler.add(preferences.useAltStd.whenModified().subscribeEDT(this::setAltSigmaEnabled));
		disposeHandler.add(preferences.sigma.whenModified().subscribeEDT(sigmaPanel::updateValue));
		disposeHandler.add(preferences.sigmaAlt.whenModified().subscribeEDT(sigmaAlt::updateValue));
		disposeHandler.add(preferences.crosshairCorrection.whenModified().subscribeEDT(crosshairCorrection::updateValue));
		disposeHandler.add(preferences.sigmaManual.whenModified().subscribeEDT(sigmaManualPanel::updateValue));
	}

	private void addDebugOptions(JPanel column, DebugReport debugReport) {
		column.add(new CheckboxPanel(styleManager, I18n.get("settings.debug_mode"), preferences.debugMode));
		FlatButton copyButton = createSmallButton(I18n.get("settings.copy_debug_report"));
		copyButton.addActionListener(__ -> {
			Toolkit.getDefaultToolkit().getSystemClipboard().setContents(new StringSelection(debugReport.create()), null);
			copyButton.setText(I18n.get("settings.debug_report_copied"));
			Timer timer = new Timer(2000, ___ -> copyButton.setText(I18n.get("settings.copy_debug_report")));
			timer.setRepeats(false);
			timer.start();
		});
		column.add(copyButton);
		FlatButton openLogFolderButton = createSmallButton(I18n.get("settings.open_log_folder"));
		openLogFolderButton.addActionListener(__ -> openLogFolder());
		column.add(openLogFolderButton);
	}

	private FlatButton createSmallButton(String text) {
		FlatButton button = new FlatButton(styleManager, text) {
			@Override
			public int getTextSize(SizePreference p) {
				return p.TEXT_SIZE_SMALL;
			}
		};
		button.setAlignmentX(0.5f);
		return button;
	}

	private static void openLogFolder() {
		try {
			Desktop.getDesktop().open(Logger.logFile().directory());
		} catch (IOException | RuntimeException e) {
			Logger.log("Cannot open the log folder", e);
		}
	}

	private void openCalibration(Supplier<ThemedDialog> dialogSupplier) {
		ThemedDialog dialog = dialogSupplier.get();
		disposeIfFailing(dialog, () -> {
			dialog.setLocation(owner.getX() - 140, owner.getY() + 30);
			styleManager.init();
			SwingUtilities.invokeLater(() -> disposeIfFailing(dialog, () -> dialog.setVisible(true)));
		});
	}

	/**
	 * All other input is ignored until the dialog is disposed.
	 */
	private static void disposeIfFailing(ThemedDialog dialog, Runnable runnable) {
		try {
			runnable.run();
		} catch (RuntimeException e) {
			Logger.log("Cannot open the calibration", e);
			dialog.dispose();
		}
	}

	private void setAltSigmaEnabled(boolean b) {
		sigmaAlt.setEnabled(b);
		sigmaAltHotkey.setEnabled(b);
	}

}
