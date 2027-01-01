package javax.swing;
import java.awt.*;
public class JRadioButton extends AbstractButton {
    public JRadioButton() { super("", null); }
    public JRadioButton(String t) { super(t, null); }
    public JRadioButton(String t, boolean on) { super(t, null); selected = on; }
    void toggle() { setSelected(group != null || !selected); }
    public Dimension getPreferredSize() { return isPreferredSizeSet() ? super.getPreferredSize() : new Dimension(widthOf(text) + 28, 22); }
    protected void paintComponent(Graphics g) {
        int y = (getHeight() - 14) / 2;
        g.setColor(Color.white);
        g.fillOval(3, y, 14, 14);
        g.setColor(Color.gray);
        g.drawOval(3, y, 13, 13);
        g.setColor(Color.black);
        if (selected) g.fillOval(7, y + 4, 6, 6);
        label(g, 22, widthOf(text));
    }
}
