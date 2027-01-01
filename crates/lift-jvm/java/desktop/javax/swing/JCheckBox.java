package javax.swing;
import java.awt.*;
public class JCheckBox extends AbstractButton {
    public JCheckBox() { super("", null); }
    public JCheckBox(String t) { super(t, null); }
    public JCheckBox(String t, boolean on) { super(t, null); selected = on; }
    void toggle() { setSelected(group != null || !selected); }
    public Dimension getPreferredSize() { return isPreferredSizeSet() ? super.getPreferredSize() : new Dimension(widthOf(text) + 28, 22); }
    protected void paintComponent(Graphics g) {
        int y = (getHeight() - 14) / 2;
        g.setColor(Color.white);
        g.fillRect(3, y, 14, 14);
        g.setColor(Color.gray);
        g.drawRect(3, y, 13, 13);
        g.setColor(Color.black);
        if (selected) { g.drawLine(6, y + 7, 9, y + 10); g.drawLine(9, y + 10, 14, y + 3); }
        label(g, 22, widthOf(text));
    }
}
