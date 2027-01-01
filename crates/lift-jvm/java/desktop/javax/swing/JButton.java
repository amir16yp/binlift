package javax.swing;
import java.awt.*;
public class JButton extends AbstractButton {
    public JButton() { super("", null); }
    public JButton(String t) { super(t, null); }
    public JButton(Icon i) { super("", i); }
    public JButton(String t, Icon i) { super(t, i); }
    public Dimension getPreferredSize() {
        if (isPreferredSizeSet()) return super.getPreferredSize();
        int w = widthOf(text) + 28, h = 26;
        if (icon != null) { w += icon.getIconWidth() + 4; h = Math.max(h, icon.getIconHeight() + 10); }
        return new Dimension(w, h);
    }
    protected void paintComponent(Graphics g) {
        g.setColor(getBackground().getRGB() == 0xffeeeeee ? Color.white : getBackground());
        g.fillRoundRect(1, 1, getWidth() - 2, getHeight() - 2, 8, 8);
        g.setColor(Color.gray);
        g.drawRoundRect(1, 1, getWidth() - 3, getHeight() - 3, 8, 8);
        label(g, 0, getWidth());
    }
}
