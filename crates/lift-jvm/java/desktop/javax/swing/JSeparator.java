package javax.swing;
import java.awt.*;
public class JSeparator extends JComponent {
    public Dimension getPreferredSize() { return new Dimension(10, 7); }
    protected void paintComponent(Graphics g) { g.setColor(Color.lightGray); g.fillRect(4, 3, getWidth() - 8, 1); }
}
