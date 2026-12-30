package ninjabrainbot.ui;

import java.awt.Component;
import java.awt.Container;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.Rectangle;
import java.util.ArrayList;
import java.util.List;

import javax.swing.AbstractButton;
import javax.swing.JLabel;
import javax.swing.JViewport;
import javax.swing.SwingConstants;
import javax.swing.SwingUtilities;
import javax.swing.plaf.basic.BasicHTML;
import javax.swing.text.View;

import ninjabrainbot.gui.components.labels.FittedLabel;

/**
 * Finds text that is cut off, controls outside of their panel and controls on top of each other.
 */
class LayoutInspector {

	private static final int TOLERANCE = 1;

	private final List<String> problems = new ArrayList<>();
	private final String context;
	private final Container root;

	private LayoutInspector(String context, Container root) {
		this.root = root;
		this.context = context;
	}

	static List<String> inspect(String context, Container root) {
		LayoutInspector inspector = new LayoutInspector(context, root);
		inspector.inspectChildren(root);
		return inspector.problems;
	}

	private void inspectChildren(Container container) {
		List<Component> controls = new ArrayList<>();
		for (Component child : container.getComponents()) {
			if (!child.isVisible() || child.getWidth() == 0 && textOf(child) == null)
				continue;
			checkInsideParent(container, child);
			checkInsideWindow(child);
			checkTextFits(child);
			if (textOf(child) != null) {
				for (Component other : controls)
					checkNoOverlap(child, other);
				controls.add(child);
			}
			if (child instanceof Container)
				inspectChildren((Container) child);
		}
	}

	private void checkInsideParent(Container parent, Component child) {
		if (textOf(child) == null || isScrolled(child))
			return;
		Rectangle bounds = child.getBounds();
		if (bounds.x < -TOLERANCE || bounds.y < -TOLERANCE || bounds.x + bounds.width > parent.getWidth() + TOLERANCE || bounds.y + bounds.height > parent.getHeight() + TOLERANCE)
			problems.add(context + ": outside of its panel (" + format(bounds) + " in " + parent.getWidth() + "x" + parent.getHeight() + "): " + describe(child));
	}

	private void checkInsideWindow(Component component) {
		if (textOf(component) == null || isScrolled(component))
			return;
		Rectangle bounds = SwingUtilities.convertRectangle(component.getParent(), component.getBounds(), root);
		if (bounds.y + bounds.height > root.getHeight() + TOLERANCE)
			problems.add(context + ": below the window (" + format(bounds) + " in " + root.getWidth() + "x" + root.getHeight() + "): " + describe(component));
	}

	private void checkTextFits(Component component) {
		String text = textOf(component);
		if (text == null)
			return;
		Dimension needed = neededSize(component);
		if (needed.width > component.getWidth() + TOLERANCE || needed.height > component.getHeight() + TOLERANCE)
			problems.add(context + ": text is cut off (needs " + needed.width + "x" + needed.height + ", has " + component.getWidth() + "x" + component.getHeight() + "): " + describe(component));
	}

	private void checkNoOverlap(Component a, Component b) {
		Rectangle overlap = textBounds(a).intersection(textBounds(b));
		if (overlap.width > TOLERANCE && overlap.height > TOLERANCE)
			problems.add(context + ": overlapping: " + describe(a) + " and " + describe(b));
	}

	/**
	 * Columns can overlap as long as the text in them does not.
	 */
	private static Rectangle textBounds(Component component) {
		Rectangle bounds = component.getBounds();
		int unusedWidth = bounds.width - neededSize(component).width;
		if (unusedWidth <= 0 || textOf(component).startsWith("<html>"))
			return bounds;
		int alignment = component instanceof JLabel ? ((JLabel) component).getHorizontalAlignment() : SwingConstants.CENTER;
		boolean isRight = alignment == SwingConstants.RIGHT || alignment == SwingConstants.TRAILING;
		int x = alignment == SwingConstants.CENTER ? unusedWidth / 2 : isRight ? unusedWidth : 0;
		return new Rectangle(bounds.x + x, bounds.y, bounds.width - unusedWidth, bounds.height);
	}

	private static Dimension neededSize(Component component) {
		String text = textOf(component);
		if (text.startsWith("<html>")) {
			// Measured like the component itself does, which depends on the scale of the screen
			View view = BasicHTML.createHTMLView((JLabel) component, text);
			view.setSize(component.getWidth(), 0);
			return new Dimension((int) Math.ceil(view.getMinimumSpan(View.X_AXIS)), (int) Math.ceil(view.getPreferredSpan(View.Y_AXIS)));
		}
		Font font = component instanceof FittedLabel ? ((FittedLabel) component).getFittedFont() : component.getFont();
		FontMetrics fontMetrics = component.getFontMetrics(font);
		return new Dimension(fontMetrics.stringWidth(text), fontMetrics.getAscent());
	}

	private static boolean isScrolled(Component component) {
		return SwingUtilities.getAncestorOfClass(JViewport.class, component) != null;
	}

	private static String textOf(Component component) {
		String text = component instanceof JLabel ? ((JLabel) component).getText() : component instanceof AbstractButton ? ((AbstractButton) component).getText() : null;
		return text == null || text.isEmpty() ? null : text;
	}

	private static String describe(Component component) {
		return component.getClass().getSimpleName() + " \"" + textOf(component) + "\"";
	}

	private static String format(Rectangle r) {
		return r.x + "," + r.y + " " + r.width + "x" + r.height;
	}

}
