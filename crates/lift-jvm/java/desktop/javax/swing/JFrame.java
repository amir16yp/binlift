package javax.swing;
import java.awt.*;
public class JFrame extends Frame implements WindowConstants {
    private JMenuBar bar;
    private final JPanel content = new JPanel(new BorderLayout());
    public JFrame() { this(""); }
    public JFrame(String t) { super(t); content.setOpaque(false); }
    public void setDefaultCloseOperation(int op) { closeOperation = op; }
    public Container getContentPane() { return this; }
    public void setContentPane(Container c) { removeAll(); if (bar != null) add(bar, BorderLayout.NORTH); add(c); }
    public void setJMenuBar(JMenuBar m) {
        if (bar != null) remove(bar);
        bar = m;
        if (m != null) add(m, BorderLayout.NORTH);
    }
}
