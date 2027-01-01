package javax.swing;
import java.awt.*;
public class JToggleButton extends JButton {
    public JToggleButton() {}
    public JToggleButton(String t) { super(t); }
    public JToggleButton(String t, boolean on) { super(t); selected = on; }
    void toggle() { setSelected(!selected); }
    protected void paintComponent(Graphics g) {
        g.setColor(selected ? Color.lightGray : Color.white);
        g.fillRoundRect(1, 1, getWidth() - 2, getHeight() - 2, 8, 8);
        g.setColor(Color.gray);
        g.drawRoundRect(1, 1, getWidth() - 3, getHeight() - 3, 8, 8);
        label(g, 0, getWidth());
    }
}
