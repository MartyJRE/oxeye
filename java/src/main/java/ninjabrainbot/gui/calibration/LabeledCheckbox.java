package ninjabrainbot.gui.calibration;

import java.awt.BorderLayout;
import java.awt.Color;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.util.function.Consumer;

import javax.swing.JPanel;

import ninjabrainbot.gui.components.preferences.CustomCheckbox;
import ninjabrainbot.gui.frames.OptionsFrame;
import ninjabrainbot.gui.style.StyleManager;

/**
 * A checkbox that does not belong to a preference.
 */
class LabeledCheckbox extends JPanel {

	private final CustomCheckbox checkbox;
	private final CalibrationLabel label;

	LabeledCheckbox(StyleManager styleManager, Consumer<Boolean> onChanged) {
		super(new BorderLayout(OptionsFrame.PADDING, 0));
		setOpaque(false);
		checkbox = new CustomCheckbox() {
			@Override
			public void onChanged(boolean ticked) {
				onChanged.accept(ticked);
			}
		};
		label = new CalibrationLabel(styleManager);
		label.addMouseListener(new MouseAdapter() {
			@Override
			public void mousePressed(MouseEvent e) {
				checkbox.doClick(0);
			}
		});
		add(checkbox, BorderLayout.WEST);
		add(label, BorderLayout.CENTER);
	}

	void show(String text, Color highlightColor, boolean isTicked) {
		label.show(text, highlightColor);
		checkbox.setSelected(isTicked);
	}

}
