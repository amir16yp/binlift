package javax.swing;
import java.awt.*;
public class JMenuBar extends JComponent implements TopBar {
    public JMenuBar() { setLayout(new FlowLayout(FlowLayout.LEFT, 0, 0)); }
    public JMenu add(JMenu m) { super.add(m); return m; }
    public Dimension getPreferredSize() { return new Dimension(super.getPreferredSize().width, 22); }
}
