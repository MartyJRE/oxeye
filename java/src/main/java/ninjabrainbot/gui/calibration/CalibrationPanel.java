package ninjabrainbot.gui.calibration;

import java.awt.BorderLayout;
import java.awt.Dimension;
import java.awt.FlowLayout;
import java.awt.Rectangle;

import javax.swing.JPanel;
import javax.swing.JScrollPane;
import javax.swing.Scrollable;
import javax.swing.border.EmptyBorder;

import ninjabrainbot.gui.buttons.FlatButton;
import ninjabrainbot.gui.components.layout.StackPanel;
import ninjabrainbot.gui.frames.OptionsFrame;
import ninjabrainbot.gui.options.ThemedScrollPane;
import ninjabrainbot.gui.style.SizePreference;
import ninjabrainbot.gui.style.StyleManager;
import ninjabrainbot.model.calibration.CalibrationWizard;
import ninjabrainbot.util.I18n;

/**
 * One page of the guided calibration, with a row of buttons at the bottom.
 */
public abstract class CalibrationPanel extends JPanel {

	protected final StyleManager styleManager;
	protected final CalibrationWizard wizard;
	private final JPanel buttons = new JPanel(new FlowLayout(FlowLayout.LEFT, OptionsFrame.PADDING, 0));

	protected CalibrationPanel(StyleManager styleManager, CalibrationWizard wizard) {
		super(new BorderLayout(0, OptionsFrame.PADDING));
		this.styleManager = styleManager;
		this.wizard = wizard;
		setOpaque(false);
		setBorder(new EmptyBorder(OptionsFrame.PADDING, OptionsFrame.PADDING, OptionsFrame.PADDING, OptionsFrame.PADDING));
		buttons.setOpaque(false);
		add(buttons, BorderLayout.SOUTH);
	}

	/**
	 * Shows the current state of the wizard.
	 */
	public abstract void update();

	protected FlatButton addButton(String textKey, Runnable onClicked) {
		FlatButton button = createButton(textKey, onClicked);
		buttons.add(button);
		return button;
	}

	protected FlatButton createButton(String textKey, Runnable onClicked) {
		FlatButton button = new FlatButton(styleManager, I18n.get(textKey)) {
			@Override
			public int getTextSize(SizePreference p) {
				return p.TEXT_SIZE_SMALL;
			}
		};
		button.addActionListener(__ -> onClicked.run());
		return button;
	}

	protected JPanel createStack() {
		return new ScrolledStackPanel();
	}

	protected JScrollPane createScrollPane(JPanel content) {
		ThemedScrollPane scrollPane = new ThemedScrollPane(styleManager, content);
		scrollPane.setBorder(null);
		scrollPane.setOpaque(false);
		scrollPane.getViewport().setOpaque(false);
		return scrollPane;
	}

	/**
	 * As wide as the scroll pane, so that text wraps.
	 */
	private static class ScrolledStackPanel extends StackPanel implements Scrollable {

		ScrolledStackPanel() {
			setOpaque(false);
		}

		@Override
		public Dimension getPreferredScrollableViewportSize() {
			return getPreferredSize();
		}

		@Override
		public int getScrollableUnitIncrement(Rectangle visibleRect, int orientation, int direction) {
			return 16;
		}

		@Override
		public int getScrollableBlockIncrement(Rectangle visibleRect, int orientation, int direction) {
			return visibleRect.height;
		}

		@Override
		public boolean getScrollableTracksViewportWidth() {
			return true;
		}

		@Override
		public boolean getScrollableTracksViewportHeight() {
			return getParent().getHeight() > getPreferredSize().height;
		}
	}

}
