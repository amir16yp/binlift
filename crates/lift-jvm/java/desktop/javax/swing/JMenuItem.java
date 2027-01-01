package javax.swing;
import java.awt.*;
public class JMenuItem extends AbstractButton {
    public JMenuItem() { super("", null); }
    public JMenuItem(String t) { super(t, null); }
    public JMenuItem(String t, int mnemonic) { super(t, null); }
    public JMenuItem(String t, Icon i) { super(t, i); }
    public void setAccelerator(KeyStroke k) {}
    public Dimension getPreferredSize() { return new Dimension(widthOf(text) + 32, 22); }
    protected void clicked() { java.awt.Popups.closeAll(); doClick(); }
    protected void paintComponent(Graphics g) {
        g.setColor(isEnabled() ? Color.black : Color.gray);
        if (selected) g.drawString("\u2713", 5, 15);
        g.drawString(text, 20, 15);
    }
}
