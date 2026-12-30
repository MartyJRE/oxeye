package ninjabrainbot.gui.components.preferences;

import java.awt.event.ActionListener;
import java.util.Enumeration;

import javax.swing.AbstractButton;
import javax.swing.Box;
import javax.swing.BoxLayout;
import javax.swing.ButtonGroup;
import javax.swing.JPanel;
import javax.swing.JRadioButton;

import ninjabrainbot.gui.components.panels.ThemedPanel;
import ninjabrainbot.gui.frames.OptionsFrame;
import ninjabrainbot.gui.style.StyleManager;

class RadioButtonGroup<T extends IMultipleChoiceOption> extends ThemedPanel {

	final ButtonGroup group;

	RadioButtonGroup(StyleManager styleManager, T[] options, T selected, boolean verticalRadioButtons) {
		super(styleManager);
		setOpaque(false);
		group = new ButtonGroup();

		setLayout(new BoxLayout(this, verticalRadioButtons ? BoxLayout.X_AXIS : BoxLayout.Y_AXIS));
		int entriesPerColumn = 10;
		int numberOfColumns = options.length / entriesPerColumn + 1;

		for (int j = 0; j < numberOfColumns; j++) {
			JPanel column = new ThemedPanel(styleManager);
			column.setLayout(new BoxLayout(column, verticalRadioButtons ? BoxLayout.Y_AXIS : BoxLayout.X_AXIS));
			if (j != 0)
				add(Box.createHorizontalStrut(16));
			add(column);
			for (int k = 0; k < entriesPerColumn; k++) {
				int i = j * entriesPerColumn + k;
				if (i >= options.length)
					break;
				T option = options[i];
				ActionListener listener = e -> onChanged(option);
				JRadioButton button = new ThemedRadioButton(styleManager, option.choiceName());
				if (selected == option)
					button.setSelected(true);
				button.addActionListener(listener);
				group.add(button);
				column.add(button);
				if (i != options.length - 1)
					column.add(verticalRadioButtons ? Box.createVerticalStrut(OptionsFrame.PADDING) : Box.createHorizontalStrut(10));
			}
			column.add(Box.createGlue());
		}
	}

	public void onChanged(T newValue) {

	}

	@Override
	public void setEnabled(boolean enabled) {
		super.setEnabled(enabled);
		Enumeration<AbstractButton> elements = this.group.getElements();
		while (elements.hasMoreElements()) {
			elements.nextElement().setEnabled(enabled);
		}
	}
}
