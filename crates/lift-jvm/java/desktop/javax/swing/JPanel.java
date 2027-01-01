package javax.swing;
import java.awt.*;
public class JPanel extends JComponent {
    public JPanel() { setLayout(new FlowLayout()); }
    public JPanel(LayoutManager l) { setLayout(l); }
    public JPanel(boolean doubleBuffered) { this(); }
    public JPanel(LayoutManager l, boolean doubleBuffered) { this(l); }
}
