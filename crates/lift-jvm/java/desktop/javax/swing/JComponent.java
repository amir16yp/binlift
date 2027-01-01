package javax.swing;
import java.awt.*;
import javax.swing.border.Border;
public class JComponent extends Container {
    private Border border;
    private boolean opaque = true;
    public void paint(Graphics g) {
        paintComponent(g);
        if (border != null) { Graphics b = g.create(); paintBorder(b); b.dispose(); }
    }
    protected void paintComponent(Graphics g) {}
    protected void paintBorder(Graphics g) { border.paintBorder(this, g, 0, 0, getWidth(), getHeight()); }
    public void setBorder(Border b) { border = b; repaint(); }
    public Border getBorder() { return border; }
    public Insets getInsets() { return border != null ? border.getBorderInsets(this) : new Insets(0, 0, 0, 0); }
    public void setDoubleBuffered(boolean b) {}
    public void setOpaque(boolean b) { opaque = b; repaint(); }
    public boolean isOpaque() { return opaque; }
    protected boolean filled() { return opaque; }
    public void setToolTipText(String s) {}
    public void setAlignmentX(float a) {}
    public void setAlignmentY(float a) {}
    protected Font used() { return getFont() != null ? getFont() : new Font("Dialog", Font.PLAIN, 12); }
    protected int widthOf(String s) { return getFontMetrics(used()).stringWidth(s); }
}
