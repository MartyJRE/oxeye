package ninjabrainbot.gui.options.sections;

import javax.swing.border.EmptyBorder;

import ninjabrainbot.event.DisposeHandler;
import ninjabrainbot.event.IObservable;
import ninjabrainbot.gui.buttons.WikiButton;
import ninjabrainbot.gui.components.labels.ThemedLabel;
import ninjabrainbot.gui.components.layout.StackPanel;
import ninjabrainbot.gui.components.preferences.CheckboxPanel;
import ninjabrainbot.gui.components.preferences.FloatPreferencePanel;
import ninjabrainbot.gui.frames.OptionsFrame;
import ninjabrainbot.gui.style.SizePreference;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.util.I18n;

public class ApiOptionsPanel extends StackPanel {

	private final FloatPreferencePanel port;
	private final CheckboxPanel localOnly;
	private final CheckboxPanel allowControl;
	private final ThemedLabel error;

	public ApiOptionsPanel(StyleManager styleManager, NinjabrainBotPreferences preferences, IObservable<String> httpServerError, DisposeHandler disposeHandler) {
		super(3 * OptionsFrame.PADDING);
		setOpaque(false);
		setBorder(new EmptyBorder(2 * OptionsFrame.PADDING, 2 * OptionsFrame.PADDING, 2 * OptionsFrame.PADDING, 2 * OptionsFrame.PADDING));

		add(new CheckboxPanel(styleManager, I18n.get("settings.enable_api"), preferences.enableHttpServer)
				.withWikiButton(new WikiButton(styleManager, "https://github.com/Ninjabrain1/Ninjabrain-Bot/wiki/API")));
		port = new FloatPreferencePanel(styleManager, I18n.get("settings.api_port"), preferences.httpPort);
		port.setDecimals(0);
		add(port);
		error = createLabel(styleManager);
		error.setForegroundColor(styleManager.currentTheme.COLOR_NEGATIVE);
		add(error);
		localOnly = new CheckboxPanel(styleManager, I18n.get("settings.api_local_only"), preferences.apiLocalOnly);
		add(localOnly);
		ThemedLabel localOnlyExplanation = createLabel(styleManager);
		localOnlyExplanation.setText("<html>" + I18n.get("settings.api_local_only_explanation") + "</html>");
		add(localOnlyExplanation);
		allowControl = new CheckboxPanel(styleManager, I18n.get("settings.api_allow_control"), preferences.apiAllowControl);
		add(allowControl);

		setApiEnabled(preferences.enableHttpServer.get());
		setError(httpServerError.get());
		disposeHandler.add(preferences.enableHttpServer.whenModified().subscribeEDT(this::setApiEnabled));
		disposeHandler.add(httpServerError.subscribeEDT(this::setError));
	}

	private static ThemedLabel createLabel(StyleManager styleManager) {
		return new ThemedLabel(styleManager) {
			@Override
			public int getTextSize(SizePreference p) {
				return p.TEXT_SIZE_SMALL;
			}
		};
	}

	private void setApiEnabled(boolean isEnabled) {
		port.setEnabled(isEnabled);
		localOnly.setEnabled(isEnabled);
		localOnly.descLabel.updateColors();
		allowControl.setEnabled(isEnabled);
		allowControl.descLabel.updateColors();
	}

	private void setError(String message) {
		error.setText(message == null ? "" : "<html>" + message + "</html>");
		error.setVisible(message != null);
	}

}
