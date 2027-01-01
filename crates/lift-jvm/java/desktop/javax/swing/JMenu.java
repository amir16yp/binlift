package javax.swing;
import java.awt.*;
public class JMenu extends JMenuItem {
    private final JPopupMenu items = new JPopupMenu();
    public JMenu() {}
    public JMenu(String t) { super(t); }
    public JMenuItem add(JMenuItem i) { return items.add(i); }
    public JMenuItem add(String t) { return items.add(new JMenuItem(t)); }
    public void addSeparator() { items.addSeparator(); }
    public Dimension getPreferredSize() { return new Dimension(widthOf(text) + 18, 22); }
    protected void clicked() {
        if (getParent() instanceof JMenuBar) items.show(this, 0, getHeight());
        else items.show(this, getWidth(), 0);
    }
    protected void paintComponent(Graphics g) {
        g.setColor(Color.black);
        g.drawString(text, 9, 15);
        if (!(getParent() instanceof JMenuBar)) g.drawString(">", getWidth() - 12, 15);
    }
}
