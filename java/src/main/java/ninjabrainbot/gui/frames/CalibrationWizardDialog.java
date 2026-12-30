package ninjabrainbot.gui.frames;

import java.awt.BorderLayout;
import java.awt.CardLayout;
import java.awt.Color;
import java.awt.Dimension;
import java.awt.FlowLayout;
import java.awt.geom.RoundRectangle2D;
import java.util.EnumMap;
import java.util.Map;

import javax.swing.JFrame;
import javax.swing.JPanel;
import javax.swing.Timer;

import ninjabrainbot.gui.calibration.CalibrationHistoryPanel;
import ninjabrainbot.gui.calibration.CalibrationPanel;
import ninjabrainbot.gui.calibration.ChecklistPanel;
import ninjabrainbot.gui.calibration.MeasurePanel;
import ninjabrainbot.gui.calibration.MethodPanel;
import ninjabrainbot.gui.calibration.ReviewPanel;
import ninjabrainbot.gui.components.labels.ThemedLabel;
import ninjabrainbot.gui.style.SizePreference;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.model.actions.IActionExecutor;
import ninjabrainbot.model.calibration.CalibrationWizard;
import ninjabrainbot.model.calibration.CalibrationWizard.Step;
import ninjabrainbot.model.datastate.calibrator.ICalibratorFactory;
import ninjabrainbot.util.I18n;

/**
 * The guided calibration for F3+C.
 */
public class CalibrationWizardDialog extends ThemedDialog {

	private static final String HISTORY = "HISTORY";
	private static final int DETECTION_INTERVAL_MILLIS = 1000;

	private final StyleManager styleManager;
	private final IActionExecutor actionExecutor;
	private final CalibrationWizard wizard;

	private final Map<Step, ThemedLabel> stepLabels = new EnumMap<>(Step.class);
	private final Map<Step, CalibrationPanel> panels = new EnumMap<>(Step.class);
	private final CardLayout cardLayout = new CardLayout();
	private final JPanel cards = new JPanel(cardLayout);
	private final Timer detectionTimer;

	private Step shownStep;
	private boolean isHistoryShown = false;
	private boolean isInputDisabled = false;
	private boolean isDisposed = false;

	public CalibrationWizardDialog(StyleManager styleManager, NinjabrainBotPreferences preferences, ICalibratorFactory calibratorFactory, IActionExecutor actionExecutor, JFrame owner) {
		super(styleManager, preferences, owner, I18n.get("calibrator.title"));
		this.styleManager = styleManager;
		this.actionExecutor = actionExecutor;
		wizard = disposeHandler.add(calibratorFactory.createCalibrationWizard());

		JPanel content = new JPanel(new BorderLayout());
		content.setOpaque(false);
		content.add(createStepsPanel(), BorderLayout.NORTH);
		cards.setOpaque(false);
		addPanel(Step.METHOD, new MethodPanel(styleManager, wizard, this::dispose, this::openHistory));
		addPanel(Step.CHECKLIST, new ChecklistPanel(styleManager, wizard));
		addPanel(Step.MEASURE, new MeasurePanel(styleManager, wizard, this::dispose));
		addPanel(Step.REVIEW, new ReviewPanel(styleManager, wizard, this::dispose));
		content.add(cards, BorderLayout.CENTER);
		add(content);

		disposeHandler.add(wizard.whenModified().subscribeEDT(__ -> update()));
		update();
		// The window and settings of the game can change while the first steps are shown
		detectionTimer = new Timer(DETECTION_INTERVAL_MILLIS, __ -> updateDetection());
		detectionTimer.start();

		// Last, since all input would be ignored for good if the dialog failed to open
		actionExecutor.disable();
		isInputDisabled = true;
	}

	public CalibrationWizard getWizard() {
		return wizard;
	}

	private JPanel createStepsPanel() {
		JPanel stepsPanel = new JPanel(new FlowLayout(FlowLayout.LEFT, OptionsFrame.PADDING, OptionsFrame.PADDING / 2));
		stepsPanel.setOpaque(false);
		for (Step step : Step.values()) {
			if (step != Step.METHOD)
				stepsPanel.add(createStepLabel(">"));
			ThemedLabel label = createStepLabel((step.ordinal() + 1) + " " + I18n.get(step.nameKey));
			stepLabels.put(step, label);
			stepsPanel.add(label);
		}
		return stepsPanel;
	}

	private ThemedLabel createStepLabel(String text) {
		return new ThemedLabel(styleManager, text) {
			@Override
			public int getTextSize(SizePreference p) {
				return p.TEXT_SIZE_SMALL;
			}

			@Override
			protected Color getForegroundColor() {
				return stepLabels.get(wizard.getStep()) == this ? styleManager.currentTheme.TEXT_COLOR_TITLE.color() : styleManager.currentTheme.TEXT_COLOR_WEAK.color();
			}
		};
	}

	private void addPanel(Step step, CalibrationPanel panel) {
		panels.put(step, panel);
		cards.add(panel, step.name());
	}

	private void openHistory() {
		CalibrationHistoryPanel historyPanel = new CalibrationHistoryPanel(styleManager, wizard, () -> {
			isHistoryShown = false;
			update();
		});
		cards.add(historyPanel, HISTORY);
		cardLayout.show(cards, HISTORY);
		isHistoryShown = true;
		shownStep = null;
	}

	private void updateDetection() {
		if (shownStep == Step.METHOD || shownStep == Step.CHECKLIST)
			panels.get(shownStep).update();
	}

	/**
	 * Shows the current state of the wizard, happens by itself when it changes.
	 */
	public void update() {
		Step step = wizard.getStep();
		panels.get(step).update();
		if (step != shownStep && !isHistoryShown) {
			shownStep = step;
			cardLayout.show(cards, step.name());
			stepLabels.values().forEach(ThemedLabel::updateColors);
		}
	}

	@Override
	public void updateBounds(StyleManager styleManager) {
		super.updateBounds(styleManager);
		int width = styleManager.size.WIDTH * 2;
		int height = styleManager.size.WIDTH * 3 / 2;
		getContentPane().getComponent(getContentPane().getComponentCount() - 1).setPreferredSize(new Dimension(width, height - titlebarPanel.getPreferredSize().height));
		setSize(width, height);
		setShape(new RoundRectangle2D.Double(0, 0, getWidth(), getHeight(), styleManager.size.WINDOW_ROUNDING, styleManager.size.WINDOW_ROUNDING));
	}

	@Override
	protected void onExitButtonClicked() {
		dispose();
	}

	@Override
	public void dispose() {
		// First, all other input is ignored for good if anything below fails
		if (isInputDisabled) {
			isInputDisabled = false;
			actionExecutor.enable();
		}
		if (isDisposed)
			return;
		isDisposed = true;
		if (detectionTimer != null)
			detectionTimer.stop();
		super.dispose();
	}

}
