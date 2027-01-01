package javax.swing;
import java.awt.*;
/** One after another, across or down, each as large as it asks. */
public class BoxLayout implements LayoutManager {
    public static final int X_AXIS = 0, Y_AXIS = 1, LINE_AXIS = 2, PAGE_AXIS = 3;
    private final boolean down;
    public BoxLayout(Container target, int axis) { down = axis == Y_AXIS || axis == PAGE_AXIS; }
    public void arrange(Container p) {
        Insets in = p.getInsets();
        int at = down ? in.top : in.left;
        for (Component c : p.getComponents()) {
            Dimension d = c.getPreferredSize();
            if (down) { c.setBounds(in.left, at, p.getWidth() - in.left - in.right, d.height); at += d.height; }
            else { c.setBounds(at, in.top, d.width, p.getHeight() - in.top - in.bottom); at += d.width; }
        }
    }
    public Dimension size(Container p) {
        int w = 0, h = 0;
        for (Component c : p.getComponents()) {
            Dimension d = c.getPreferredSize();
            if (down) { w = Math.max(w, d.width); h += d.height; } else { w += d.width; h = Math.max(h, d.height); }
        }
        Insets in = p.getInsets();
        return new Dimension(w + in.left + in.right, h + in.top + in.bottom);
    }
}
