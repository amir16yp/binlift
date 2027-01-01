package javax.swing;
import java.awt.*;
/** A list of items over everything else. */
public class JPopupMenu extends JComponent {
    public JPopupMenu() { setLayout(null); }
    public JMenuItem add(JMenuItem i) { super.add(i); return i; }
    public void addSeparator() { super.add(new JSeparator()); }
    public void show(Component over, int x, int y) {
        int ax = x, ay = y;
        for (Component c = over; c.getParent() != null; c = c.getParent()) { ax += c.getX(); ay += c.getY(); }
        int w = 80, h = 4;
        for (Component c : getComponents()) {
            Dimension d = c.getPreferredSize();
            w = Math.max(w, d.width);
            c.setBounds(0, h - 2, 0, d.height);
            h += d.height;
        }
        for (Component c : getComponents()) c.setSize(w, c.getHeight());
        setBounds(ax, ay, w, h);
        java.awt.Popups.open(this);
    }
    public void setVisible(boolean v) { super.setVisible(v); if (!v) java.awt.Popups.close(this); }
    protected void paintComponent(Graphics g) {
        g.setColor(Color.white);
        g.fillRect(0, 0, getWidth(), getHeight());
    }
    protected void paintBorder(Graphics g) {
        g.setColor(Color.gray);
        g.drawRect(0, 0, getWidth() - 1, getHeight() - 1);
    }
    public void paint(Graphics g) { paintComponent(g); paintBorder(g); }
}
