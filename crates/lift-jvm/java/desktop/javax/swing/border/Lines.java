package javax.swing.border;
import java.awt.*;
/** Every border: a margin, a line around it, and a title on the line. */
public class Lines implements Border {
    private final Insets in;
    private final Color line;
    private final int thick;
    private final String title;
    public Lines(Insets in, Color line, int thick, String title) { this.in = in; this.line = line; this.thick = thick; this.title = title; }
    public Insets getBorderInsets(Component c) { return new Insets(in.top, in.left, in.bottom, in.right); }
    public void paintBorder(Component c, Graphics g, int x, int y, int w, int h) {
        if (line == null) return;
        g.setColor(line);
        int top = title == null ? y : y + 7;
        for (int i = 0; i < thick; i++) g.drawRect(x + i, top + i, w - 1 - 2 * i, h - (top - y) - 1 - 2 * i);
        if (title != null) {
            g.setColor(c.getBackground());
            g.fillRect(x + 6, y, g.getFontMetrics().stringWidth(title) + 6, 14);
            g.setColor(Color.black);
            g.drawString(title, x + 9, y + 12);
        }
    }
}
